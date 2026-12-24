//! The builders of token collateral on the live forms (docs/DESIGN-TOKEN-LIVE.md, 3, 4, "As built, T1" and "As built,
//! T2"): a token leg deposited by both sides' signatures (its vault born), the end of a token position stated (a close, a
//! liquidation, a close through the side's exit note on the form of both margins; on the 249 form a close of the side
//! behind by anyone where its reserve is called, and a side's own end showing the reserve its note asks), its point 0
//! answered, each point of a row of it answered (a futures price, the token's price, the token row), and a vault note
//! paid by anyone. Each builds one transaction for the engine; the statement's apply is
//! `bilateral_build::bilateral_apply`, which writes the vault note (an entry of flag 2) under the registry's id, and on
//! the 249 form the note of the side behind at the statement's place (flag 0), which the reserve's payer applies
//! (`either_build::apply_behind`), and its dispute `bilateral_build::bilateral_point`. And the tokens a run takes: a
//! token of KOB's reference program born whole to one key (`token_create`), and a holding split (`token_send`).

use kaspa_consensus_core::Hash;
use silverscript_abi::ArtifactValue;

use crate::backed::TokenOf;
use crate::bilateral::Bilateral;
use crate::either::Either;
use crate::reserve::Reserve;
use crate::bilateral_build::{copy_in, head, keep_out, point_args, point_ends, slot_in};
use crate::committee::blake2b;
use crate::error::{invalid, Error, Result};
use crate::kob::TokenState;
use crate::oracle_build::{OBuilt, ODraft, OLive};
use crate::state::sm8;
use crate::thin::{Pointed, PosWithdraw, Row, Statement, KIND_POSITION_CLOSE};
use crate::thin_artifacts as pinned;
use crate::thin_build::{hash_spk, token_in, Cited, LibScript, Payer};
use crate::token::{deposited, deposited_behind, token_leg, PartNoteLive, TokenEnd, TokenPosition, VaultLive, VaultNoteLive, VAULT_VALUE};
use crate::tx::{Arg, FeeMode};

fn iv(v: i64) -> Arg {
    Arg::V(ArtifactValue::Int(v))
}

fn bv(b: Vec<u8>) -> Arg {
    Arg::V(ArtifactValue::Bytes(b))
}

/// What a deposit of tokens wrote: the position after, the vault and its tokens' state.
#[derive(Clone, Debug)]
pub struct Deposited {
    pub position: TokenPosition,
    pub vault: VaultLive,
    pub custody: TokenState,
}

/// `KpfBiDepositToken.deposit`: `amount` of the token side's tokens `tokens` enter the position (input 0) as `side`'s
/// margin, of the scale `scale`, the cap `cap` and the haircut `h`, priced by `committee` (the first leg's where none is
/// given). Input 1 the copy, input 2 the tokens, input 3 the funder's first coin (whose outpoint the vault's id is of);
/// output 0 the position with the leg, holding VAULT_VALUE more, output 1 the copy, output 2 the vault, output 3 the
/// tokens owned by the vault's id, output 4 the token side's token change. Both sides sign, and the tokens' owner (the
/// token side) signs their leave.
#[allow(clippy::too_many_arguments)]
pub fn token_deposit(lib: &[u8; 32], position: &OLive<Bilateral>, script: &LibScript, tokens: &OLive<TokenState>, side: i64, amount: i64, scale: i64, cap: i64, h: i64, committee: Option<[u8; 32]>, p: Payer) -> Result<(OBuilt, Deposited)> {
    let x = &position.s;
    let rid = position.id.ok_or_else(|| Error::Invalid("the position carries no covenant id".into()))?;
    let tid = tokens.id.ok_or_else(|| Error::Invalid("the tokens carry no covenant id".into()))?;
    let Some(coin) = p.funds.first() else { return invalid("tokens enter with a coin of the funder's: it gives birth to the vault") };
    let owner = x.key_of(side).ok_or_else(|| Error::Invalid("a token leg is side a's (1) or b's (2) margin".into()))?;
    if amount <= 0 || amount > tokens.s.amount || tokens.s.scheme != crate::kob::SCHEME_P2PK || tokens.s.owner != owner {
        return invalid("the tokens are the token side's own (owned by its key), and no fewer than enter");
    }
    let token = TokenOf::reference(tid.as_bytes(), tokens.s.ext.as_bytes());
    let vault = VaultLive { rid: rid.as_bytes(), token, amount };
    // (The vault's id is of the coin that gives birth to it and of its output, the third: known before the leg names it.)
    let born = kaspa_consensus_core::tx::TransactionOutput { value: VAULT_VALUE as u64, script_public_key: hash_spk(lib, &vault.hash()), covenant: None };
    let vid = kaspa_consensus_core::hashing::covenant_id::covenant_id(coin.outpoint, std::iter::once((2u32, &born)));
    let committee = committee.or_else(|| x.legs.first().map(|l| l.committee)).ok_or_else(|| Error::Invalid("the position has no leg".into()))?;
    let tl = token_leg(&token, committee, side, amount, scale, cap, h, vid.as_bytes());
    // An input that landed at or after the position cooldown: the funder's coin (input 3), or the position (0).
    let (f, f_landed) = if coin.daa as i64 >= x.cooldown {
        (3, coin.daa as i64)
    } else if position.daa as i64 >= x.cooldown {
        (0, position.daa as i64)
    } else {
        return invalid("the position says a time before which nothing is added to it: fund with a coin that landed at or after it");
    };
    let next = deposited(x, tl, position.daa as i64, f_landed)?;
    let custody = TokenState::covid(amount, vid, tokens.s.ext);
    let change = (tokens.s.amount > amount).then(|| TokenState::p2pk(tokens.s.amount - amount, tokens.s.owner, tokens.s.ext));
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, position, &x.hash(), 1, 0, "bilateral position", 0)?;
    let mut args = head(0);
    args.extend([
        bv(x.terms()), bv(x.legs_root().to_vec()), bv(x.moving()), bv(tl.bytes()), bv(token.id.to_vec()), bv(token.tpl.to_vec()), iv(token.pre), iv(token.suf), bv(token.ext.to_vec()),
        iv(2), iv(2), iv(3), iv(f), iv(3), Arg::Sig(x.a_key), Arg::Sig(x.b_key),
    ]);
    let (_, lid) = copy_in(&mut d, lib, script, "KpfBiDepositToken", "deposit", args)?;
    let states: Vec<TokenState> = std::iter::once(custody.clone()).chain(change.clone()).collect();
    let (ti, _) = token_in(&mut d, tokens, &states, Some(tokens.s.owner))?;
    d.out(position.value + VAULT_VALUE as u64, hash_spk(lib, &next.hash()), Some((0, id)), "token position", None);
    keep_out(&mut d, script, 1, lid)?;
    let vo = d.genesis_script(hash_spk(lib, &vault.hash()), VAULT_VALUE as u64, 3, false, "vault");
    let co = d.out(VAULT_VALUE as u64, custody.spk(), Some((ti as u16, tid)), "the vault's tokens", None);
    if let Some(c) = &change {
        d.out(tokens.value.max(VAULT_VALUE as u64), c.spk(), Some((ti as u16, tid)), "the token side's tokens", None);
    }
    if (ti, vo, co) != (2, 2, 3) {
        return invalid("the places of the tokens, the vault and its tokens are not the ones the script is told");
    }
    d.fund(p.funds, &p.change_to);
    Ok((d.finish()?, Deposited { position: next, vault, custody }))
}

/// `KpfBiDepositTokenBehind.deposit` (T2, 4.1): `amount` of the tokens `tokens` of the side in the position (input 0, a
/// position of 249 bytes whose other side is behind its reserve) enter its margin, of the scale `scale`, the cap `cap`
/// and the haircut `h`, priced by `committee` (the first leg's where none is given). The places of `token_deposit`; no
/// reserve is spent. Both keys sign (the side behind's is its reserve owner's), and the tokens' owner signs their leave.
#[allow(clippy::too_many_arguments)]
pub fn token_deposit_behind(lib: &[u8; 32], position: &OLive<Either>, script: &LibScript, tokens: &OLive<TokenState>, amount: i64, scale: i64, cap: i64, h: i64, committee: Option<[u8; 32]>, p: Payer) -> Result<(OBuilt, Deposited)> {
    let e = &position.s;
    if e.nb() != 1 {
        return invalid("a token leg on the 249 form enters a position of one side behind its reserve: a position of both sides behind takes none (docs/DESIGN-TOKEN-LIVE.md 2.1)");
    }
    let side = if e.behind(crate::cross::SIDE_A) { crate::cross::SIDE_B } else { crate::cross::SIDE_A };
    let x = &e.x;
    let rid = position.id.ok_or_else(|| Error::Invalid("the position carries no covenant id".into()))?;
    let tid = tokens.id.ok_or_else(|| Error::Invalid("the tokens carry no covenant id".into()))?;
    let Some(coin) = p.funds.first() else { return invalid("tokens enter with a coin of the funder's: it gives birth to the vault") };
    let owner = x.key_of(side).ok_or_else(|| Error::Invalid("a side is a (1) or b (2)".into()))?;
    if amount <= 0 || amount > tokens.s.amount || tokens.s.scheme != crate::kob::SCHEME_P2PK || tokens.s.owner != owner {
        return invalid("the tokens are the side in the position's own (owned by its key), and no fewer than enter");
    }
    let token = TokenOf::reference(tid.as_bytes(), tokens.s.ext.as_bytes());
    let vault = VaultLive { rid: rid.as_bytes(), token, amount };
    let born = kaspa_consensus_core::tx::TransactionOutput { value: VAULT_VALUE as u64, script_public_key: hash_spk(lib, &vault.hash()), covenant: None };
    let vid = kaspa_consensus_core::hashing::covenant_id::covenant_id(coin.outpoint, std::iter::once((2u32, &born)));
    let committee = committee.or_else(|| x.legs.first().map(|l| l.committee)).ok_or_else(|| Error::Invalid("the position has no leg".into()))?;
    let tl = token_leg(&token, committee, side, amount, scale, cap, h, vid.as_bytes());
    let (f, f_landed) = if coin.daa as i64 >= x.cooldown {
        (3, coin.daa as i64)
    } else if position.daa as i64 >= x.cooldown {
        (0, position.daa as i64)
    } else {
        return invalid("the position says a time before which nothing is added to it: fund with a coin that landed at or after it");
    };
    let next = deposited_behind(e, tl, position.daa as i64, f_landed)?;
    let custody = TokenState::covid(amount, vid, tokens.s.ext);
    let change = (tokens.s.amount > amount).then(|| TokenState::p2pk(tokens.s.amount - amount, tokens.s.owner, tokens.s.ext));
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, position, &e.hash(), 1, 0, "position", 0)?;
    let mut args = head(0);
    args.extend([
        bv(x.terms()), bv(x.legs_root().to_vec()), bv(e.moving()), bv(tl.bytes()), bv(token.id.to_vec()), bv(token.tpl.to_vec()), iv(token.pre), iv(token.suf), bv(token.ext.to_vec()),
        iv(2), iv(2), iv(3), iv(f), iv(3), Arg::Sig(x.a_key), Arg::Sig(x.b_key),
    ]);
    let (_, lid) = copy_in(&mut d, lib, script, "KpfBiDepositTokenBehind", "deposit", args)?;
    let states: Vec<TokenState> = std::iter::once(custody.clone()).chain(change.clone()).collect();
    let (ti, _) = token_in(&mut d, tokens, &states, Some(tokens.s.owner))?;
    d.out(position.value + VAULT_VALUE as u64, hash_spk(lib, &next.hash()), Some((0, id)), "token position", None);
    keep_out(&mut d, script, 1, lid)?;
    let vo = d.genesis_script(hash_spk(lib, &vault.hash()), VAULT_VALUE as u64, 3, false, "vault");
    let co = d.out(VAULT_VALUE as u64, custody.spk(), Some((ti as u16, tid)), "the vault's tokens", None);
    if let Some(c) = &change {
        d.out(tokens.value.max(VAULT_VALUE as u64), c.spk(), Some((ti as u16, tid)), "the token side's tokens", None);
    }
    if (ti, vo, co) != (2, 2, 3) {
        return invalid("the places of the tokens, the vault and its tokens are not the ones the script is told");
    }
    d.fund(p.funds, &p.change_to);
    Ok((d.finish()?, Deposited { position: next, vault, custody }))
}

/// The payload of a token statement: its legs as its fixed part commits to them, the token leg last
/// (`post::Legs`, where the members read the market of a disputed price).
pub fn legs_token(a: &TokenPosition) -> crate::post::Legs {
    let mut legs: Vec<Vec<u8>> = (0..a.x.legs.len()).map(|i| a.x.leg_bytes_at(i)).collect();
    legs.push(a.tl.bytes());
    crate::post::Legs { fixed: a.fixed_hash(), legs }
}

/// `KpfBiStateToken.state`: the statement `st` (saying `said`, its vault note of `u` units) on the token position
/// (input 0); its stater signs. Output 0 the statement, holding the position's coins and the bond; output 1 the copy.
/// Locked to `t0`. Nothing is checked here: what the script refuses is refused when it is run.
pub fn token_state(lib: &[u8; 32], position: &OLive<TokenPosition>, script: &LibScript, st: &Statement, said: &[u8], u: i64, p: Payer) -> Result<OBuilt> {
    if blake2b(said) != st.arg {
        return invalid("what is shown as stated is not what the statement's argument is the hash of");
    }
    let a = &position.s;
    if a.on_249() {
        // (The note's side and what it asks, of the end the statement says.)
        let tk = PosWithdraw::read(said).ok_or_else(|| Error::Invalid("what is stated is not an end's".into()))?;
        let n = a.note_of(st.kind, &tk, st.t0, &st.stater_key).ok_or_else(|| Error::Invalid("no end the rule writes: give the note's side and ask (`token_state_behind`)".into()))?;
        return token_state_behind(lib, position, script, st, said, n.side, n.asked, u, None, p);
    }
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, position, &a.hash(), 1, 0, "token position", 0)?;
    let mut args = head(0);
    args.extend([bv(a.fixed_hash().to_vec()), bv(a.moving()), iv(st.kind), iv(st.t0), bv(said.to_vec()), bv(st.outs.bytes()), bv(st.stater_key.to_vec()), bv(a.form()), bv(vec![]), iv(u), Arg::Sig(st.stater_key)]);
    let (_, lid) = copy_in(&mut d, lib, script, "KpfBiStateToken", "state", args)?;
    d.lock(st.t0 as u64);
    d.payload = legs_token(a).payload();
    d.out(position.value + st.bond as u64, hash_spk(lib, &st.hash()), Some((0, id)), "token statement", None);
    keep_out(&mut d, script, 1, lid)?;
    d.fund(p.funds, &p.change_to);
    d.finish()
}

/// `KpfBiStateTokenBehind.state` (T2, 4.1): the statement `st` (saying `said`, its note of the side `ns` asking `asked`,
/// its vault note of `u` units) on the token position of 249 bytes (input 0); its stater signs. Where `shown` is given
/// (a stranger's close of the side behind: its called reserve; a side's own statement: the reserve its note asks), it is
/// input 2, named at places 1 and 2, and written again as it is at output 2. Output 0 the statement, holding the
/// position's coins and the bond; output 1 the copy. Locked to `t0`. Nothing is checked here.
#[allow(clippy::too_many_arguments)]
pub fn token_state_behind(lib: &[u8; 32], position: &OLive<TokenPosition>, script: &LibScript, st: &Statement, said: &[u8], ns: i64, asked: i64, u: i64, shown: Option<&OLive<Reserve>>, p: Payer) -> Result<OBuilt> {
    if blake2b(said) != st.arg {
        return invalid("what is shown as stated is not what the statement's argument is the hash of");
    }
    let a = &position.s;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, position, &a.hash(), 1, 0, "token position", 0)?;
    let mut args = head(0);
    if shown.is_some() {
        args[0] = bv([0i64, 2, 2].iter().flat_map(|w| sm8(*w)).collect());
    }
    let (rf, rm) = match shown {
        Some(r) => (r.s.fixed_hash().to_vec(), r.s.moving()),
        None => (vec![0; 32], vec![0; 171]),
    };
    args.extend([bv(a.fixed_hash().to_vec()), bv(a.moving()), iv(st.kind), iv(st.t0), bv(said.to_vec()), bv(st.outs.bytes()), bv(st.stater_key.to_vec()), bv(a.form()), iv(ns), iv(asked), bv(rf), bv(rm), iv(u), Arg::Sig(st.stater_key)]);
    let (_, lid) = copy_in(&mut d, lib, script, "KpfBiStateTokenBehind", "state", args)?;
    if let Some(r) = shown {
        slot_in(&mut d, lib, r, &r.s.hash(), 1, 1, "the reserve shown", 0)?;
    }
    d.lock(st.t0 as u64);
    d.payload = legs_token(a).payload();
    d.out(position.value + st.bond as u64, hash_spk(lib, &st.hash()), Some((0, id)), "token statement", None);
    keep_out(&mut d, script, 1, lid)?;
    if let Some(r) = shown {
        d.out(r.value, hash_spk(lib, &r.s.hash()), Some((0, id)), "the reserve shown, as it is", None);
    }
    d.fund(p.funds, &p.change_to);
    d.finish()
}

/// An end on the 249 form by a side's own key (a close, or a liquidation of the side in the position by the side
/// behind's), showing `reserve`, the reserve its note asks (IR5-3: a note that asks it more than the position holds;
/// `TokenPosition::end_shows`).
#[allow(clippy::too_many_arguments)]
pub fn token_end_shown(lib: &[u8; 32], position: &OLive<TokenPosition>, reserve: &OLive<Reserve>, script: &LibScript, kind: i64, side: i64, a: &[i64], p_tok: i64, t0: i64, p: Payer) -> Result<(OBuilt, Statement, PosWithdraw, TokenEnd)> {
    let x = &position.s;
    let key = x.x.key_of(crate::bilateral::stater_of(kind, side)).ok_or_else(|| Error::Invalid("a side is a (1) or b (2)".into()))?;
    let (st, tk, e) = x.end_by_shown(kind, side, a, p_tok, t0, position.value as i64, key, Some(&reserve.s))?;
    let (n, _) = e.note.ok_or_else(|| Error::Invalid("an end of the 249 form writes a note".into()))?;
    Ok((token_state_behind(lib, position, script, &st, &tk.said(), n.side, n.asked, e.u, Some(reserve), p)?, st, tk, e))
}

/// Anyone's close on the 249 form of the side behind, its reserve `reserve` called (4.3, "Under a call"), at the prices
/// `a` and `p_tok` of `t0`, stated by `stater`.
#[allow(clippy::too_many_arguments)]
pub fn token_close_by_anyone(lib: &[u8; 32], position: &OLive<TokenPosition>, reserve: &OLive<Reserve>, script: &LibScript, a: &[i64], p_tok: i64, t0: i64, stater: [u8; 32], p: Payer) -> Result<(OBuilt, Statement, PosWithdraw, TokenEnd)> {
    let (st, tk, e) = position.s.closed_by_anyone(a, p_tok, t0, position.value as i64, stater, &reserve.s)?;
    let (n, _) = e.note.ok_or_else(|| Error::Invalid("an end of the 249 form writes a note".into()))?;
    Ok((token_state_behind(lib, position, script, &st, &tk.said(), n.side, n.asked, e.u, Some(reserve), p)?, st, tk, e))
}

/// `KpfBiStateToken.state` of an exit (docs/DESIGN-EXIT-ONE.md, 2.3; docs/DESIGN-TOKEN-LIVE.md, 5): the close `st` of a
/// side of the token position (input 0) through that side's exit note `note` (input 2, named at places 1 and 2, its
/// `xn` shown with the chain before its leg k and leg k, a futures leg), by any key, the note's fee the last entry and
/// the vault note the one before. Output 0 the statement, output 1 the copy, output 2 the note again.
#[allow(clippy::too_many_arguments)]
pub fn token_state_exit(lib: &[u8; 32], position: &OLive<TokenPosition>, note: &OLive<crate::exit::ExitNote>, script: &LibScript, st: &Statement, said: &[u8], u: i64, p: Payer) -> Result<OBuilt> {
    if blake2b(said) != st.arg {
        return invalid("what is shown as stated is not what the statement's argument is the hash of");
    }
    let a = &position.s;
    let mut d = ODraft::new(p.rate, FeeMode::Priority);
    let id = slot_in(&mut d, lib, position, &a.hash(), 1, 0, "token position", 0)?;
    let mut args = head(0);
    args[0] = bv([0i64, 2, 2].iter().flat_map(|w| sm8(*w)).collect());
    args.extend([bv(a.fixed_hash().to_vec()), bv(a.moving()), iv(st.kind), iv(st.t0), bv(said.to_vec()), bv(st.outs.bytes()), bv(st.stater_key.to_vec()), bv(a.form()), bv(note.s.xn_183(&a.x)), iv(u), Arg::Sig(st.stater_key)]);
    let (_, lid) = copy_in(&mut d, lib, script, "KpfBiStateToken", "state", args)?;
    slot_in(&mut d, lib, note, &note.s.hash(), 1, 1, "the side's exit note", 0)?;
    d.lock(st.t0 as u64);
    d.payload = legs_token(a).payload();
    d.out(position.value + st.bond as u64, hash_spk(lib, &st.hash()), Some((0, id)), "token statement", None);
    keep_out(&mut d, script, 1, lid)?;
    d.out(note.value, hash_spk(lib, &note.s.hash()), Some((0, id)), "the side's exit note, again", None);
    d.fund(p.funds, &p.change_to);
    d.finish()
}

/// An exit of a token position: the close of `side` at the prices `a` and `p_tok` of `t0` by `stater` (any key) through
/// the side's exit note, whose trigger holds at its leg's row (a stop, a take or its time) and which keeps nothing; the
/// note's fee out of the side's coin due (the model's `TokenPosition::end_by` with the fee).
#[allow(clippy::too_many_arguments)]
pub fn token_exit(lib: &[u8; 32], position: &OLive<TokenPosition>, note: &OLive<crate::exit::ExitNote>, script: &LibScript, side: i64, a: &[i64], p_tok: i64, t0: i64, stater: [u8; 32], p: Payer) -> Result<(OBuilt, Statement, PosWithdraw, TokenEnd)> {
    let x = &position.s;
    let n = &note.s;
    if n.side != side || !n.on_183(&x.x).is_some_and(|m| m.k == n.k) || n.keep_lo != 0 || n.keep_hi != 0 {
        return invalid("the exit note is not of this side (its key, the terms, the side's time, the birth, its leg), or keeps units: a token position is not parted (T1)");
    }
    let k = n.k as usize;
    let price = *a.get(k.wrapping_sub(1)).ok_or_else(|| Error::Invalid("the ticket's leg has no price".into()))?;
    if !n.fires(price, t0, x.x.t.g_bps, KIND_POSITION_CLOSE, 0) {
        return invalid("the exit note's trigger does not hold at these prices and this time");
    }
    let (st, tk, e) = x.end_by(KIND_POSITION_CLOSE, side, a, p_tok, t0, position.value as i64, stater, Some(n.fee))?;
    Ok((token_state_exit(lib, position, note, script, &st, &tk.said(), e.u, p)?, st, tk, e))
}

/// A close (kind 4) of `side` by its own key at the prices `a` of the other legs and `p_tok` of the token, of `t0`.
#[allow(clippy::too_many_arguments)]
pub fn token_close(lib: &[u8; 32], position: &OLive<TokenPosition>, script: &LibScript, side: i64, a: &[i64], p_tok: i64, t0: i64, p: Payer) -> Result<(OBuilt, Statement, PosWithdraw, TokenEnd)> {
    let (st, tk, e) = position.s.close(side, a, p_tok, t0, position.value as i64)?;
    Ok((token_state(lib, position, script, &st, &tk.said(), e.u, p)?, st, tk, e))
}

/// A liquidation (kind 3) of `side`, whole, by the other side's key at the prices `a` and `p_tok` of `t0`.
#[allow(clippy::too_many_arguments)]
pub fn token_liquidate(lib: &[u8; 32], position: &OLive<TokenPosition>, script: &LibScript, side: i64, a: &[i64], p_tok: i64, t0: i64, p: Payer) -> Result<(OBuilt, Statement, PosWithdraw, TokenEnd)> {
    let (st, tk, e) = position.s.liq(side, a, p_tok, t0, position.value as i64)?;
    Ok((token_state(lib, position, script, &st, &tk.said(), e.u, p)?, st, tk, e))
}

/// `KpfStmtVoid.void` of the token statement `obj` that landed outside its max delay, shown the token position `on` it
/// binds (216 bytes, as any position of both margins: `TokenPosition::shown`), ended by `ender`
/// (`thin_build::stated_void_shown`): late before its stater may state again, 0.1 KAS to the ender, a quarter of the
/// rest of the stake into the other side's margin, the rest of the bond to the stater. Output 0 the token position again
/// (returned: `TokenPosition::voided`, its token leg kept), output 1 the copy.
pub fn token_void(lib: &[u8; 32], obj: &OLive<Statement>, on: &TokenPosition, script: &LibScript, ender: [u8; 32], p: Payer) -> Result<(OBuilt, TokenPosition)> {
    if on.hash() != obj.s.position {
        return invalid("the token position shown is not the one the statement binds (its stater's time written)");
    }
    let b = crate::thin_build::stated_void_shown(lib, obj, &on.shown(), script, ender, p)?;
    let after = on.voided(&obj.s, obj.daa);
    if b.tx.outputs.first().map(|o| &o.script_public_key) != Some(&hash_spk(lib, &after.hash())) {
        return invalid("the void writes a position that is not the token position again: refused");
    }
    Ok((b, after))
}

/// `KpfBiStateTokenWithdraw.state` (step T3.1): the withdrawal `st` (kind 2, saying `said`), or the step (kind 3 that cuts,
/// docs/DESIGN-H3-H4.md, 3.2), on the token position of both margins (input 0); its stater signs. Output 0 the statement, holding the position's coins and the bond; output 1
/// the copy. Locked to `t0`. Nothing is checked here: what the script refuses is refused when it is run.
pub fn token_take_state(lib: &[u8; 32], position: &OLive<TokenPosition>, script: &LibScript, st: &Statement, said: &[u8], p: Payer) -> Result<OBuilt> {
    if blake2b(said) != st.arg {
        return invalid("what is shown as stated is not what the statement's argument is the hash of");
    }
    let a = &position.s;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, position, &a.hash(), 1, 0, "token position", 0)?;
    let mut args = head(0);
    args.extend([bv(a.fixed_hash().to_vec()), bv(a.moving()), iv(st.kind), iv(st.t0), bv(said.to_vec()), bv(st.outs.bytes()), bv(st.stater_key.to_vec()), bv(a.form()), Arg::Sig(st.stater_key)]);
    let (_, lid) = copy_in(&mut d, lib, script, "KpfBiStateTokenWithdraw", "state", args)?;
    d.lock(st.t0 as u64);
    d.payload = legs_token(a).payload();
    d.out(position.value + st.bond as u64, hash_spk(lib, &st.hash()), Some((0, id)), "token withdrawal", None);
    keep_out(&mut d, script, 1, lid)?;
    d.fund(p.funds, &p.change_to);
    d.finish()
}

/// A withdrawal (kind 2, step T3.1) by `side`'s own key of `amount` out of the token position at the prices `a` of the
/// other legs and `p_tok` of the token, of `t0`: every leg entered again at its price (a mark), cutting the futures leg
/// `k` by `u` (0: none; a part), or the token leg leaving (`out`), as `TokenPosition::take` states it.
#[allow(clippy::too_many_arguments)]
pub fn token_withdraw(lib: &[u8; 32], position: &OLive<TokenPosition>, script: &LibScript, side: i64, amount: i64, a: &[i64], p_tok: i64, t0: i64, k: i64, u: i64, out: bool, p: Payer) -> Result<(OBuilt, Statement, PosWithdraw)> {
    let (st, tk) = position.s.take(side, amount, a, p_tok, t0, position.value as i64, k, u, out)?;
    Ok((token_take_state(lib, position, script, &st, &tk.said(), p)?, st, tk))
}

/// The least step (docs/DESIGN-H3-H4.md, 3) of `side` on the futures leg `k` by the other side's key at the prices `a` of
/// the other legs and `p_tok` of the token, of `t0` (`TokenPosition::step`).
#[allow(clippy::too_many_arguments)]
pub fn token_step(lib: &[u8; 32], position: &OLive<TokenPosition>, script: &LibScript, side: i64, k: i64, a: &[i64], p_tok: i64, t0: i64, p: Payer) -> Result<(OBuilt, Statement, PosWithdraw)> {
    let (st, tk) = position.s.step(side, k, a, p_tok, t0, position.value as i64)?;
    Ok((token_take_state(lib, position, script, &st, &tk.said(), p)?, st, tk))
}

/// `KpfBiAnswerWithdrawToken.answer`: the point 0 of a disputed withdrawal or step on `on`, the token position as the statement
/// binds it. The verdict is the model's (`TokenPosition::take_end_right`); with `force` the one given, for whoever tests
/// that the script refuses it.
#[allow(clippy::too_many_arguments)]
pub fn token_answer_take(lib: &[u8; 32], obj: &OLive<Pointed>, on: &TokenPosition, tk: &PosWithdraw, script: &LibScript, rkey: [u8; 32], p: Payer, force: Option<bool>) -> Result<(OBuilt, bool)> {
    let q = &obj.s;
    let c = &q.st;
    if c.arg != tk.arg() || (c.kind != crate::thin::KIND_POSITION_WITHDRAW && force.is_none() && !on.is_cut(c.kind, tk)) || on.hash() != c.position {
        return invalid("the statement is not the withdrawal or the step given, on the token position it binds (its stater's time written)");
    }
    let right = force.unwrap_or_else(|| on.end_right(c.kind, tk, &c.stater_key, &c.outs, c.held));
    if force.is_none() && q.point != 0 && right {
        return invalid("a point other than the one disputed is answered only where it is wrong");
    }
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, obj, &q.hash(), 1, 0, "disputed token withdrawal", 0)?;
    let mut args = head(0);
    args.extend([bv(on.terms()), bv(on.legs_root().to_vec()), bv(on.moving()), iv(c.kind)]);
    args.extend(point_args(q, tk.said(), 0, rkey, right));
    args.extend([bv(on.x.legs_root().to_vec()), bv(on.tl.bytes())]);
    let (_, lid) = copy_in(&mut d, lib, script, "KpfBiAnswerWithdrawToken", "answer", args)?;
    point_ends(&mut d, lib, obj, script, id, lid, right, rkey, None, p)?;
    Ok((d.finish()?, right))
}

/// The hand-over of `side` of the token position (input 0) to `to` (step T3.3), the leaver's key and the newcomer's
/// signing, the newcomer paying the leaver `price` in the same transaction: `KpfBiHandOver`, its fixed part unopened, on
/// the 249 form of the side in the position, the token's (docs/DESIGN-H3-H4.md, 2.1).
/// Input 1 the copy, inputs 2 on the funding (one landed at or after the side's time, else the position); output 0 the
/// token position, its key and time written; output 1 the copy. Returns the position after (`TokenPosition::handed`).
#[allow(clippy::too_many_arguments)]
pub fn token_hand_over(lib: &[u8; 32], position: &OLive<TokenPosition>, script: &LibScript, side: i64, to: [u8; 32], price: i64, p: Payer) -> Result<(OBuilt, TokenPosition)> {
    let a = &position.s;
    let leaver = a.x.key_of(side).ok_or_else(|| Error::Invalid("a side is a (1) or b (2)".into()))?;
    let f = crate::bilateral_build::landed_at_or_after(a.x.time_of(side).unwrap_or(0), position.daa, p.funds, 2)?;
    let f_landed = if f == 0 { position.daa } else { p.funds[f as usize - 2].daa };
    let next = a.handed(side, to, position.daa as i64, f_landed as i64, position.value as i64)?;
    if price < 0 {
        return invalid("what the newcomer pays is not below zero (a leaver that pays to be taken out adds its own coins)");
    }
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, position, &a.hash(), 1, 0, "token position", 0)?;
    let mut args = head(0);
    args.extend([bv(a.fixed_hash().to_vec()), bv(a.moving()), iv(side), bv(to.to_vec()), iv(f), Arg::Sig(leaver), Arg::Sig(to)]);
    let (_, lid) = copy_in(&mut d, lib, script, "KpfBiHandOver", "handOver", args)?;
    d.out(position.value, hash_spk(lib, &next.hash()), Some((0, id)), "token position", None);
    keep_out(&mut d, script, 1, lid)?;
    if price > 0 {
        d.payout(price, &leaver, "what the newcomer pays the leaver");
    }
    d.fund(p.funds, &p.change_to);
    Ok((d.finish()?, next))
}

/// The hand-over of `token_hand_over` with what it writes given (a test's forgeries): the side, the newcomer, the
/// position written `next_hash`, and the two keys that sign (the leaver's place, the newcomer's).
#[allow(clippy::too_many_arguments)]
pub fn token_hand_over_as(lib: &[u8; 32], position: &OLive<TokenPosition>, script: &LibScript, side: i64, to: [u8; 32], next_hash: [u8; 32], signers: [[u8; 32]; 2], p: Payer) -> Result<OBuilt> {
    let a = &position.s;
    let f = crate::bilateral_build::landed_at_or_after(a.x.time_of(side).unwrap_or(0), position.daa, p.funds, 2)?;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, position, &a.hash(), 1, 0, "token position", 0)?;
    let mut args = head(0);
    args.extend([bv(a.fixed_hash().to_vec()), bv(a.moving()), iv(side), bv(to.to_vec()), iv(f), Arg::Sig(signers[0]), Arg::Sig(signers[1])]);
    let (_, lid) = copy_in(&mut d, lib, script, "KpfBiHandOver", "handOver", args)?;
    d.out(position.value, hash_spk(lib, &next_hash), Some((0, id)), "token position", None);
    keep_out(&mut d, script, 1, lid)?;
    d.fund(p.funds, &p.change_to);
    d.finish()
}

/// The script that answers the point 0 of a statement of `kind` saying `tk` on `on`: a withdrawal's or a step's
/// (`KpfBiAnswerWithdrawToken`), or an end's (`close_answer_of`).
pub fn end_answer_of(on: &TokenPosition, kind: i64, tk: &PosWithdraw) -> &'static str {
    if kind == crate::thin::KIND_POSITION_WITHDRAW || on.is_cut(kind, tk) {
        "KpfBiAnswerWithdrawToken"
    } else {
        close_answer_of(on)
    }
}

/// The source of the script that states a statement of `kind` saying `tk` on `on`: a withdrawal's or a step's
/// (`KpfBiStateTokenWithdraw`), or an end's (`state_of`).
pub fn state_of_kind(on: &TokenPosition, kind: i64, tk: &PosWithdraw) -> &'static str {
    if kind == crate::thin::KIND_POSITION_WITHDRAW || on.is_cut(kind, tk) {
        "KpfBiStateTokenWithdraw"
    } else {
        state_of(on)
    }
}

fn point_of_token(obj: &OLive<Pointed>, on: &TokenPosition, tk: &PosWithdraw) -> Result<()> {
    let c = &obj.s.st;
    if c.arg != tk.arg() || !(crate::thin::KIND_POSITION_WITHDRAW..=KIND_POSITION_CLOSE).contains(&c.kind) {
        return invalid("the statement is not the one given, or not of kind 2 to 4");
    }
    if on.hash() != c.position {
        return invalid("the token position is not the one the statement binds (its stater's time written)");
    }
    Ok(())
}

/// `KpfBiAnswerCloseToken.answer`: the point 0 of a disputed end on `on`, the token position as the statement binds it.
/// The verdict is the model's (`TokenPosition::end_right`); with `force` the one given, for whoever tests that the
/// script refuses it. The units shown are the script's own (`answer_u`).
#[allow(clippy::too_many_arguments)]
pub fn token_answer_close(lib: &[u8; 32], obj: &OLive<Pointed>, on: &TokenPosition, tk: &PosWithdraw, script: &LibScript, rkey: [u8; 32], p: Payer, force: Option<bool>) -> Result<(OBuilt, bool)> {
    point_of_token(obj, on, tk)?;
    let q = &obj.s;
    let c = &q.st;
    if c.kind == crate::thin::KIND_POSITION_WITHDRAW {
        return invalid("a withdrawal's end is KpfBiAnswerWithdrawToken's (`token_answer_take`)");
    }
    if force.is_none() && on.is_cut(c.kind, tk) {
        return invalid("a step's end is KpfBiAnswerWithdrawToken's (`token_answer_take`)");
    }
    let right = force.unwrap_or_else(|| on.end_right(c.kind, tk, &c.stater_key, &c.outs, c.held));
    if force.is_none() && q.point != 0 && right {
        return invalid("a point other than the one disputed is answered only where it is wrong");
    }
    token_answer_close_u(lib, obj, on, tk, script, rkey, p, right, on.answer_u(c.kind, tk, &c.stater_key))
}

/// `token_answer_close` with the verdict and the units shown as given (a test's forgeries).
#[allow(clippy::too_many_arguments)]
pub fn token_answer_close_u(lib: &[u8; 32], obj: &OLive<Pointed>, on: &TokenPosition, tk: &PosWithdraw, script: &LibScript, rkey: [u8; 32], p: Payer, right: bool, u: i64) -> Result<(OBuilt, bool)> {
    let q = &obj.s;
    let c = &q.st;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, obj, &q.hash(), 1, 0, "disputed token statement", 0)?;
    let mut args = head(0);
    args.extend([bv(on.terms()), bv(on.legs_root().to_vec()), bv(on.moving()), iv(c.kind)]);
    args.extend(point_args(q, tk.said(), 0, rkey, right));
    args.extend([bv(c.outs.bytes()), bv(on.x.legs_root().to_vec()), bv(on.tl.bytes()), iv(u)]);
    // (The 249 form's twin takes the same arguments but the legs, which the form of both margins is shown of a
    // liquidation: the whole's refusal reads them.)
    if !on.on_249() {
        let legs = if c.kind == crate::thin::KIND_POSITION_LIQUIDATE { (0..on.x.legs.len()).flat_map(|i| on.x.leg_bytes_at(i)).collect() } else { vec![] };
        args.push(bv(legs));
    }
    let (_, lid) = copy_in(&mut d, lib, script, close_answer_of(on), "answer", args)?;
    point_ends(&mut d, lib, obj, script, id, lid, right, rkey, None, p)?;
    Ok((d.finish()?, right))
}

/// The script that answers the end of a statement on `on`: `KpfBiAnswerCloseToken`, or its twin of the 249 form.
pub fn close_answer_of(on: &TokenPosition) -> &'static str {
    if on.on_249() {
        "KpfBiAnswerCloseTokenBehind"
    } else {
        "KpfBiAnswerCloseToken"
    }
}

/// The script that states an end on `on`: `KpfBiStateToken`, or its twin of the 249 form.
pub fn state_of(on: &TokenPosition) -> &'static str {
    if on.on_249() {
        "KpfBiStateTokenBehind"
    } else {
        "KpfBiStateToken"
    }
}

/// The leg of row `i` (from 1) of a statement on `on`, and the chain before it: a futures leg, or the token leg last.
pub fn row_leg(on: &TokenPosition, i: usize) -> Option<(Vec<u8>, [u8; 32])> {
    let n = on.x.legs.len();
    if i >= 1 && i <= n {
        Some((on.x.leg_bytes_at(i - 1), on.x.chain_before(i - 1)))
    } else if i == n + 1 {
        Some((on.tl.bytes(), on.x.legs_root()))
    } else {
        None
    }
}

/// The leg and the chain before row `i` (from 1) as its point `at` is answered (review IR26-3): of a row's point (odd), a
/// row that carries the root is the token row whatever its place, opened by the chain of the other legs and the token
/// leg; else the leg of its place (`row_leg`).
pub fn row_opened(on: &TokenPosition, tk: &PosWithdraw, at: i64, i: usize) -> Option<(Vec<u8>, [u8; 32])> {
    if at % 2 == 1 && tk.rows.get(i.wrapping_sub(1)).is_some_and(|r| r.g == on.legs_root()) {
        return Some((on.tl.bytes(), on.x.legs_root()));
    }
    row_leg(on, i)
}

/// The model's verdict of the point `at` (1 to 2n) of a statement on `on` saying `tk` by `stater_key`, of a price by the
/// band `band` of the note cited (`None` where no citation is shown): a futures row's price by `thin::price_verdict`,
/// the token's price by `TokenPosition::token_price_verdict` or 0's rule, the token row by `token_row_right`. `None` where
/// no verdict is proved (a price between the ends, or a price shown no citation that needs one).
pub fn point_verdict(on: &TokenPosition, tk: &PosWithdraw, kind: i64, stater_key: &[u8; 32], at: i64, band: Option<(i64, i64, i64)>) -> Option<bool> {
    let i = ((at + 1) / 2) as usize;
    let row = *tk.rows.get(i.checked_sub(1)?)?;
    let before = if i >= 2 { tk.rows[i - 2] } else { Row::ZERO };
    let (leg, prev) = row_opened(on, tk, at, i)?;
    let token = leg.len() == crate::token::TOKEN_LEG_LEN;
    if prev != before.g || row.a < 0 {
        return Some(false);
    }
    if at % 2 == 1 {
        return token.then(|| on.token_row_right(&before, &row, TokenPosition::step_units(kind, tk)));
    }
    if token && on.zero_free(kind, row.a, stater_key) {
        return Some(true);
    }
    let (lo, hi, spread) = band?;
    let g = on.x.t.g_bps;
    if token {
        on.token_price_verdict(row.a, lo, hi, g, spread, stater_key)
    } else {
        let l = on.x.legs[i - 1];
        crate::thin::price_verdict(&l, row.a, lo, hi, g, spread, crate::thin::stater_favours_up(stater_key, &on.x.a_key, &on.x.b_key, &l))
    }
}

/// `KpfBiAnswerPriceToken.answer`: the point `at` of a disputed statement on `on` (as it binds it) that the token
/// family answers: a price 2i (a futures leg's or the token's, cited at input 2 by `cite`, or the token's price of 0 in a
/// close by a side's key, right with no citation) or the token row's point 2n - 1. The verdict is the model's
/// (`point_verdict`), refused where it proves neither; with `force` the one given.
#[allow(clippy::too_many_arguments)]
pub fn token_answer_point(lib: &[u8; 32], obj: &OLive<Pointed>, on: &TokenPosition, tk: &PosWithdraw, script: &LibScript, cite: Option<(&LibScript, &Cited)>, rkey: [u8; 32], p: Payer, force: Option<bool>) -> Result<(OBuilt, bool)> {
    token_answer_point_at(lib, obj, on, tk, script, cite, obj.s.point, rkey, p, force)
}

/// `token_answer_point` of the point `at`, which may be another point than the one disputed: then answered WRONG alone.
#[allow(clippy::too_many_arguments)]
pub fn token_answer_point_at(lib: &[u8; 32], obj: &OLive<Pointed>, on: &TokenPosition, tk: &PosWithdraw, script: &LibScript, cite: Option<(&LibScript, &Cited)>, at: i64, rkey: [u8; 32], p: Payer, force: Option<bool>) -> Result<(OBuilt, bool)> {
    point_of_token(obj, on, tk)?;
    let q = &obj.s;
    let c = &q.st;
    let i = ((at + 1) / 2) as usize;
    if at < 1 || i > tk.rows.len() {
        return invalid("the point is beyond the trace, or 0");
    }
    let (leg, prev) = row_opened(on, tk, at, i).ok_or_else(|| Error::Invalid("the row is beyond the legs".into()))?;
    if at % 2 == 1 && leg.len() != crate::token::TOKEN_LEG_LEN {
        return invalid("a futures row (2i - 1) is KpfStmtAnswerRow's: this script answers the token row's");
    }
    let band = cite.map(|(_, k)| (k.note.lo, k.note.hi, k.note.spread_bps));
    if let Some((_, k)) = cite {
        let (committee, market) = (leg[34..66].to_vec(), leg[1..33].to_vec());
        if k.note.committee[..] != committee[..] || k.note.market[..] != market[..] || k.note.t0 != c.t0 || k.note.spread_bps * 4 > on.x.t.g_bps {
            return invalid("the citation is not of the leg's committee and market and the statement's time, or the committee's spread leaves the tolerance no margin");
        }
    }
    let right = match force {
        Some(v) => v,
        None => point_verdict(on, tk, c.kind, &c.stater_key, at, band).ok_or_else(|| Error::Invalid(if cite.is_some() { crate::thin::NEITHER.into() } else { "this price is answered by a citation".into() }))?,
    };
    if at != q.point && right && force.is_none() {
        return invalid("a point other than the one disputed is answered only where it is wrong");
    }
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, obj, &q.hash(), 1, 0, "disputed token statement", 0)?;
    let places: Vec<u8> = if cite.is_some() { [0i64, 2, 2].iter().flat_map(|w| sm8(*w)).collect() } else { vec![0; 24] };
    let mut args = vec![bv(places), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(on.terms()), bv(on.legs_root().to_vec()), bv(on.moving()), iv(c.kind)];
    args.extend(point_args(q, tk.said(), at, rkey, right));
    args.extend([bv(prev.to_vec()), bv(leg)]);
    let (_, lid) = copy_in(&mut d, lib, script, "KpfBiAnswerPriceToken", "answer", args)?;
    let at_cite = match cite {
        Some((s, k)) => Some((s, crate::thin_build::cite_in(&mut d, lib, s, k)?.0)),
        None => None,
    };
    point_ends(&mut d, lib, obj, script, id, lid, right, rkey, at_cite, p)?;
    Ok((d.finish()?, right))
}

/// `KpfBiPayVaultNote.pay`: anyone pays the vault note `note` of the vault `vault` (its tokens `tokens`): `u` units to the
/// note's `to`, the rest to its `owner`, each owned by its key. Input 0 the vault, input 1 the copy, input 2 the vault
/// note, input 3 the tokens; output 0 the first token output, output 1 the copy, output 2 the second where there are two.
/// Input 4 is one coin of the payer, the largest it has, and no other input stands (review A24C-1): the script takes no
/// input that could ask an output of its own.
/// Returns the tokens' states written, in their outputs' order.
pub fn token_pay_vault(lib: &[u8; 32], vault: &OLive<VaultLive>, note: &OLive<VaultNoteLive>, tokens: &OLive<TokenState>, script: &LibScript, p: Payer) -> Result<(OBuilt, Vec<TokenState>)> {
    let (v, n) = (&vault.s, &note.s);
    let vid = vault.id.ok_or_else(|| Error::Invalid("the vault carries no covenant id".into()))?;
    let tid = tokens.id.ok_or_else(|| Error::Invalid("the tokens carry no covenant id".into()))?;
    if n.leg.vault != vid.as_bytes() || n.leg.amount != v.amount || note.id.map(|x| x.as_bytes()) != Some(v.rid) || !(0..=v.amount).contains(&n.u) {
        return invalid("the vault note is of a leg that names this vault and its amount, under the id the vault says, and pays 0 units to the amount");
    }
    if tokens.s.amount != v.amount || tokens.s.owner != vid.as_bytes() || tokens.s.scheme != crate::kob::SCHEME_COVID || tid.as_bytes() != v.token.id {
        return invalid("the tokens are the vault's: of its token and amount, owned by its id");
    }
    let to = (n.u > 0).then(|| TokenState::p2pk(n.u, n.to, tokens.s.ext));
    let rest = (n.u < v.amount).then(|| TokenState::p2pk(v.amount - n.u, n.owner, tokens.s.ext));
    let states: Vec<TokenState> = to.iter().chain(rest.iter()).cloned().collect();
    let coin = p.funds.iter().max_by_key(|u| u.amount).ok_or_else(|| Error::Invalid("a vault note is paid with one coin of the payer's".into()))?.clone();
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let who: Vec<u8> = [0i64, 2, 2].iter().flat_map(|w| sm8(*w)).collect();
    let k = &v.token;
    let args = vec![
        bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(v.rid.to_vec()), bv(k.id.to_vec()), bv(k.tpl.to_vec()), iv(k.pre), iv(k.suf), bv(k.ext.to_vec()),
        bv(n.leg.bytes()), bv(n.to.to_vec()), iv(n.u), bv(n.owner.to_vec()), iv(3),
    ];
    slot_in(&mut d, lib, vault, &v.hash(), 1, 0, "vault", 0)?;
    let (_, lid) = copy_in(&mut d, lib, script, "KpfBiPayVaultNote", "pay", args)?;
    slot_in(&mut d, lib, note, &n.hash(), 1, 1, "vault note", 0)?;
    let (ti, _) = token_in(&mut d, tokens, &states, None)?;
    if ti != 3 {
        return invalid("the place of the tokens is not the one the script is told");
    }
    d.out(VAULT_VALUE as u64, states[0].spk(), Some((ti as u16, tid)), if to.is_some() { "the units owed, to the other side's key" } else { "the tokens, back to the token side's key" }, None);
    keep_out(&mut d, script, 1, lid)?;
    if states.len() == 2 {
        d.out(VAULT_VALUE as u64, states[1].spk(), Some((ti as u16, tid)), "the rest, back to the token side's key", None);
    }
    d.fund(std::slice::from_ref(&coin), &p.change_to);
    Ok((d.finish()?, states))
}

/// The source that a part note's payment and a vault note's are parts of, and what the first wrote: the vault that goes on,
/// its tokens, and the units its key was paid.
#[derive(Clone, Debug)]
pub struct PartPaid {
    pub vault: VaultLive,
    pub custody: TokenState,
    pub paid: TokenState,
}

/// What the sender puts under the units a part note pays (docs/DESIGN-H3-H4.md, decision 424): 1 KAS where they are its
/// own, who has it back with them; else the note's 0.2 KAS, which it would give away.
pub fn part_coins(n: &PartNoteLive, funder: &[u8; 32]) -> u64 {
    (if n.to == *funder { VAULT_VALUE } else { crate::reserve::NOTE_MIN }) as u64
}

/// `KpfBiPayVaultNote.pay` of the note of a part (docs/DESIGN-H3-H4.md, 3.4): anyone pays `note` out of the vault `vault`
/// (its tokens `tokens`): `v` units to the note's key, the rest staying the vault's, which goes on with them. Inputs as
/// `token_pay_vault`'s; output 0 the units paid, holding `coins`, 1 the copy, 2 the vault's tokens, 3 the vault.
#[allow(clippy::too_many_arguments)]
pub fn token_pay_part(lib: &[u8; 32], vault: &OLive<VaultLive>, note: &OLive<PartNoteLive>, tokens: &OLive<TokenState>, script: &LibScript, coins: u64, p: Payer) -> Result<(OBuilt, PartPaid)> {
    let (v, n) = (&vault.s, &note.s);
    let vid = vault.id.ok_or_else(|| Error::Invalid("the vault carries no covenant id".into()))?;
    let tid = tokens.id.ok_or_else(|| Error::Invalid("the tokens carry no covenant id".into()))?;
    if n.leg.vault != vid.as_bytes() || note.id.map(|x| x.as_bytes()) != Some(v.rid) || !(1..n.leg.amount).contains(&n.v) {
        return invalid("the note of a part is of a leg that names this vault, under the id the vault says, and pays 1 unit to all but one");
    }
    if n.leg.amount != v.amount {
        return invalid(format!("the note is of the vault at {} units, and it holds {}: the notes of a vault are paid in the order they were written, an earlier one first", n.leg.amount, v.amount));
    }
    if tokens.s.amount != v.amount || tokens.s.owner != vid.as_bytes() || tokens.s.scheme != crate::kob::SCHEME_COVID || tid.as_bytes() != v.token.id {
        return invalid("the tokens are the vault's: of its token and amount, owned by its id");
    }
    let out = PartPaid {
        vault: VaultLive { amount: v.amount - n.v, ..*v },
        custody: TokenState::covid(v.amount - n.v, vid, tokens.s.ext),
        paid: TokenState::p2pk(n.v, n.to, tokens.s.ext),
    };
    let b = token_pay_part_as(lib, vault, note, tokens, script, &out, coins, p)?;
    Ok((b, out))
}

/// `token_pay_part` with what it writes given (a test's forgeries).
#[allow(clippy::too_many_arguments)]
pub fn token_pay_part_as(lib: &[u8; 32], vault: &OLive<VaultLive>, note: &OLive<PartNoteLive>, tokens: &OLive<TokenState>, script: &LibScript, out: &PartPaid, coins: u64, p: Payer) -> Result<OBuilt> {
    let (v, n) = (&vault.s, &note.s);
    let vid = vault.id.ok_or_else(|| Error::Invalid("the vault carries no covenant id".into()))?;
    let tid = tokens.id.ok_or_else(|| Error::Invalid("the tokens carry no covenant id".into()))?;
    let coin = p.funds.iter().max_by_key(|u| u.amount).ok_or_else(|| Error::Invalid("the note of a part is paid with one coin of the payer's".into()))?.clone();
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let who: Vec<u8> = [0i64, 2, 2].iter().flat_map(|w| sm8(*w)).collect();
    let k = &v.token;
    let args = vec![
        bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(v.rid.to_vec()), bv(k.id.to_vec()), bv(k.tpl.to_vec()), iv(k.pre), iv(k.suf), bv(k.ext.to_vec()),
        bv(n.leg.bytes()), bv(n.to.to_vec()), iv(n.v), bv(vid.as_bytes().to_vec()), iv(3),
    ];
    slot_in(&mut d, lib, vault, &v.hash(), 1, 0, "vault", 0)?;
    let (_, lid) = copy_in(&mut d, lib, script, "KpfBiPayVaultNote", "pay", args)?;
    slot_in(&mut d, lib, note, &n.hash(), 1, 1, "note of a part", 0)?;
    let (ti, _) = token_in(&mut d, tokens, &[out.paid.clone(), out.custody.clone()], None)?;
    if ti != 3 {
        return invalid("the place of the tokens is not the one the script is told");
    }
    d.out(coins, out.paid.spk(), Some((ti as u16, tid)), "the units owed, to the other side's key", None);
    keep_out(&mut d, script, 1, lid)?;
    d.out(tokens.value, out.custody.spk(), Some((ti as u16, tid)), "the vault's tokens that stay", None);
    d.out(vault.value, hash_spk(lib, &out.vault.hash()), Some((0, vid)), "the vault, with the rest", None);
    d.fund(std::slice::from_ref(&coin), &p.change_to);
    d.finish()
}

/// `KpfBiDeposit.deposit` on a token position (2.5: an addition takes it, its fixed part unopened): anyone adds `delta`
/// to `side`'s margin, the cheaper way for the token side to close (7). Output 0 the position, holding `delta` more. On
/// the 249 form `KpfBiDepositBehind`'s, of the side in the position alone.
pub fn token_add(lib: &[u8; 32], position: &OLive<TokenPosition>, script: &LibScript, side: i64, delta: i64, p: Payer) -> Result<(OBuilt, TokenPosition)> {
    let a = &position.s;
    let f = crate::bilateral_build::landed_at_or_after(a.x.cooldown, position.daa, p.funds, 2)?;
    let f_landed = if f == 0 { position.daa } else { p.funds[f as usize - 2].daa };
    let x = if a.on_249() { a.either().deposited(side, delta, position.daa as i64, f_landed as i64)?.x } else { a.x.added(side, delta, position.daa as i64, f_landed as i64)? };
    let next = TokenPosition { x, ..a.clone() };
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, position, &a.hash(), 1, 0, "token position", 0)?;
    let mut args = head(0);
    args.extend([bv(a.fixed_hash().to_vec()), bv(a.moving()), iv(side), iv(delta), iv(f)]);
    let (_, lid) = copy_in(&mut d, lib, script, add_of(a), "deposit", args)?;
    d.out(position.value + delta as u64, hash_spk(lib, &next.hash()), Some((0, id)), "token position", None);
    keep_out(&mut d, script, 1, lid)?;
    d.fund(p.funds, &p.change_to);
    Ok((d.finish()?, next))
}

/// The script that adds coins to `on`: `KpfBiDeposit`, or `KpfBiDepositBehind` on the 249 form.
pub fn add_of(on: &TokenPosition) -> &'static str {
    if on.on_249() {
        "KpfBiDepositBehind"
    } else {
        "KpfBiDeposit"
    }
}

/// The built `KpfBiState.state` of the statement `st` on a token position (input 0), shown the fixed part, the moving
/// part and `form` as given: what a test runs to see the built statement refuse a token position whatever form it is
/// shown (2.5, S8). Output 0 the statement, output 1 the copy.
pub fn built_state_on(lib: &[u8; 32], position: &OLive<TokenPosition>, script: &LibScript, st: &Statement, said: &[u8], form: Vec<u8>, p: Payer) -> Result<OBuilt> {
    let a = &position.s;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, position, &a.hash(), 1, 0, "token position", 0)?;
    let mut args = head(0);
    args.extend([bv(a.fixed_hash().to_vec()), bv(a.moving()), iv(st.kind), iv(st.t0), bv(said.to_vec()), bv(st.outs.bytes()), bv(st.stater_key.to_vec()), bv(form), bv(vec![]), Arg::Sig(st.stater_key)]);
    let (_, lid) = copy_in(&mut d, lib, script, "KpfBiState", "state", args)?;
    d.lock(st.t0 as u64);
    d.out(position.value + st.bond as u64, hash_spk(lib, &st.hash()), Some((0, id)), "statement", None);
    keep_out(&mut d, script, 1, lid)?;
    d.fund(p.funds, &p.change_to);
    d.finish()
}

/// The built `KpfBiStateBehind.state` or `KpfBiStateLegsBehind.state` (`name`) of the statement `st` on a token position
/// of 249 bytes (input 0), shown its fixed part, its moving part and `form` as given, its note `ns` asking `asked`: what
/// a test runs to see a built statement of the 249 form refuse a token position whatever form it is shown (2.5, S8).
#[allow(clippy::too_many_arguments)]
pub fn built_state_behind_on(lib: &[u8; 32], position: &OLive<TokenPosition>, script: &LibScript, name: &'static str, st: &Statement, said: &[u8], form: Vec<u8>, ns: i64, asked: i64, p: Payer) -> Result<OBuilt> {
    let a = &position.s;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, position, &a.hash(), 1, 0, "token position", 0)?;
    let mut args = head(0);
    args.extend([bv(a.fixed_hash().to_vec()), bv(a.moving()), iv(st.kind), iv(st.t0), bv(said.to_vec()), bv(st.outs.bytes()), bv(st.stater_key.to_vec()), bv(form), iv(ns), iv(asked), bv(vec![0; 32]), bv(vec![0; 171]), bv(vec![]), Arg::Sig(st.stater_key)]);
    let (_, lid) = copy_in(&mut d, lib, script, name, "state", args)?;
    d.lock(st.t0 as u64);
    d.out(position.value + st.bond as u64, hash_spk(lib, &st.hash()), Some((0, id)), "statement", None);
    keep_out(&mut d, script, 1, lid)?;
    d.fund(p.funds, &p.change_to);
    d.finish()
}

/// The built `KpfBiCloseBoth.close` of a token position: both sign and the position ends with no vault note, its vault
/// unpaid for good (2.5). The script takes it, its fixed part unopened: the tool refuses it
/// (`position close --both` of a token position). What a test runs to show why.
pub fn built_close_both_on(lib: &[u8; 32], position: &OLive<TokenPosition>, script: &LibScript, to_a: i64, to_b: i64, p: Payer) -> Result<OBuilt> {
    let a = &position.s;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    slot_in(&mut d, lib, position, &a.hash(), 1, 0, "token position", 0)?;
    let mut args = head(0);
    args.extend([bv(a.fixed_hash().to_vec()), bv(a.moving()), Arg::Sig(a.x.a_key), Arg::Sig(a.x.b_key)]);
    let (_, lid) = copy_in(&mut d, lib, script, "KpfBiCloseBoth", "close", args)?;
    d.payout(to_a, &a.x.a_key, "side a");
    keep_out(&mut d, script, 1, lid)?;
    d.fund(p.funds, &p.change_to);
    d.payout(to_b, &a.x.b_key, "side b");
    d.finish()
}

/// The deposit of `token_deposit` with what it shows and writes given (a test's forgeries): the position input's state
/// `h_in`, its terms, root and moving part as shown, the leg, the token, the tokens' states written (the vault's and the
/// change), the position written `next_hash` and what it holds, the input `f`, and the two keys that sign. Inputs and
/// outputs at `token_deposit`'s places.
#[allow(clippy::too_many_arguments)]
pub fn token_deposit_as<T>(lib: &[u8; 32], position: &OLive<T>, h_in: [u8; 32], shown: (Vec<u8>, [u8; 32], Vec<u8>), script: &LibScript, tokens: &OLive<TokenState>, tl: &crate::token::TokenLeg, token: &TokenOf, vault: &VaultLive, states: &[TokenState], next_hash: [u8; 32], out_value: u64, f: i64, signers: [[u8; 32]; 2], p: Payer) -> Result<OBuilt> {
    deposit_as("KpfBiDepositToken", lib, position, h_in, shown, script, tokens, tl, token, vault, states, next_hash, out_value, f, signers, p)
}

/// `token_deposit_as` of `KpfBiDepositTokenBehind` (T2): the moving part shown of 249 bytes.
#[allow(clippy::too_many_arguments)]
pub fn token_deposit_behind_as<T>(lib: &[u8; 32], position: &OLive<T>, h_in: [u8; 32], shown: (Vec<u8>, [u8; 32], Vec<u8>), script: &LibScript, tokens: &OLive<TokenState>, tl: &crate::token::TokenLeg, token: &TokenOf, vault: &VaultLive, states: &[TokenState], next_hash: [u8; 32], out_value: u64, f: i64, signers: [[u8; 32]; 2], p: Payer) -> Result<OBuilt> {
    deposit_as("KpfBiDepositTokenBehind", lib, position, h_in, shown, script, tokens, tl, token, vault, states, next_hash, out_value, f, signers, p)
}

#[allow(clippy::too_many_arguments)]
fn deposit_as<T>(name: &'static str, lib: &[u8; 32], position: &OLive<T>, h_in: [u8; 32], shown: (Vec<u8>, [u8; 32], Vec<u8>), script: &LibScript, tokens: &OLive<TokenState>, tl: &crate::token::TokenLeg, token: &TokenOf, vault: &VaultLive, states: &[TokenState], next_hash: [u8; 32], out_value: u64, f: i64, signers: [[u8; 32]; 2], p: Payer) -> Result<OBuilt> {
    let tid = tokens.id.ok_or_else(|| Error::Invalid("the tokens carry no covenant id".into()))?;
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, position, &h_in, 1, 0, "bilateral position", 0)?;
    let mut args = head(0);
    args.extend([
        bv(shown.0), bv(shown.1.to_vec()), bv(shown.2), bv(tl.bytes()), bv(token.id.to_vec()), bv(token.tpl.to_vec()), iv(token.pre), iv(token.suf), bv(token.ext.to_vec()),
        iv(2), iv(2), iv(3), iv(f), iv(3), Arg::Sig(signers[0]), Arg::Sig(signers[1]),
    ]);
    let (_, lid) = copy_in(&mut d, lib, script, name, "deposit", args)?;
    let (ti, _) = token_in(&mut d, tokens, states, Some(tokens.s.owner))?;
    d.out(out_value, hash_spk(lib, &next_hash), Some((0, id)), "token position", None);
    keep_out(&mut d, script, 1, lid)?;
    d.genesis_script(hash_spk(lib, &vault.hash()), VAULT_VALUE as u64, 3, false, "vault");
    for s in states {
        d.out(VAULT_VALUE as u64, s.spk(), Some((ti as u16, tid)), "tokens", None);
    }
    d.fund(p.funds, &p.change_to);
    d.finish()
}

// ---------------------------------------------------------------- tokens to test with: a birth and a split

/// The most units a token is born with: KOB's bound (`issue::MAX_SUPPLY`, vendor/kob/crates/kob-protocol/src/issue.rs),
/// far below 64 bits, since a script reckons an amount times a price in a 64-bit integer.
pub const TOKEN_SUPPLY_MAX: i64 = 2_900_000_000_000_000_000;

/// The payload of a token's birth as KOB writes it (`genesis_states::encode`,
/// vendor/kob/crates/kob-protocol/src/genesis_states.rs): `"KOBG" | 1 | count | count x (length | state)`, the states
/// of the holdings born, in their outputs' order. A holding's state is not on the chain until it is spent (its output
/// is the hash of its script): this payload lets KOB's readers (an indexer, a wallet of the same key) list it from its
/// birth. It proves nothing: a reader keeps a state only where the script it makes is the output's.
pub fn birth_payload(states: &[TokenState]) -> Vec<u8> {
    let mut v = b"KOBG".to_vec();
    v.extend([1, states.len() as u8]);
    for s in states {
        let b = s.state_bytes();
        v.push(b.len() as u8);
        v.extend(b);
    }
    v
}

/// The birth of a token of KOB's reference KCC-20 program (`KCC20Ref`, 3 token inputs and 3 outputs, the program
/// [`TokenState`] decodes and `KpfBiDepositToken` takes): its whole supply, `amount` units, as one holding owned by the key
/// `to` (owner scheme 0, borrowing off, the extension commitment of KOB's fixed-supply standard, 32 zero bytes), at output
/// 0 under a covenant id born of the funder's first coin (input 0) and that output, as KOB's genesis (`issue::build_genesis`;
/// `kob token create --program 3x3` writes a declaration of its name first, which no script here reads). No input of the
/// program is spent, so nobody can make more of it: the supply is fixed. The payload is KOB's ([`birth_payload`]). The
/// holding holds 1 KAS, as every token output of the tool.
pub fn token_create(amount: i64, to: [u8; 32], p: Payer) -> Result<(OBuilt, TokenState)> {
    if amount <= 0 || amount > TOKEN_SUPPLY_MAX {
        return invalid(format!("a token is born with 1 to {TOKEN_SUPPLY_MAX} units (KOB's bound: a script reckons an amount times a price in 64 bits)"));
    }
    if p.funds.is_empty() {
        return invalid("a token is born of a coin of the funder's: no coin is given");
    }
    let s = TokenState::p2pk(amount, to, Hash::from_bytes([0; 32]));
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    d.payload = birth_payload(std::slice::from_ref(&s));
    d.genesis_script(s.spk(), VAULT_VALUE as u64, 0, false, "the new token's whole supply, owned by its key");
    d.fund(p.funds, &p.change_to);
    Ok((d.finish()?, s))
}

/// A send of `amount` units of the holding `tokens` (owned by a key, which signs as the program's leader) to the key `to`,
/// the rest back to the holding's owner: the program's `transfer` with its next states, output 0 the units sent and
/// output 1 the rest (where any is left), each under the token's id. The units sent hold 1 KAS; the rest holds what the
/// holding held, 1 KAS at the least (the whole sent: the units sent hold it). Returns the states written, in their
/// outputs' order.
pub fn token_send(tokens: &OLive<TokenState>, amount: i64, to: [u8; 32], p: Payer) -> Result<(OBuilt, Vec<TokenState>)> {
    let tid = tokens.id.ok_or_else(|| Error::Invalid("the holding carries no covenant id: not a token's".into()))?;
    let t = &tokens.s;
    if t.scheme != crate::kob::SCHEME_P2PK {
        return invalid("the holding is owned by a covenant id (a vault's or an order's), not by a key: its own script spends it");
    }
    if amount <= 0 || amount > t.amount {
        return invalid(format!("a send is of 1 to the {} units the holding has", t.amount));
    }
    let kept = tokens.value.max(VAULT_VALUE as u64);
    let sent = TokenState::p2pk(amount, to, t.ext);
    let rest = (t.amount > amount).then(|| TokenState { amount: t.amount - amount, ..t.clone() });
    let states: Vec<TokenState> = std::iter::once(sent).chain(rest).collect();
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let (ti, _) = token_in(&mut d, tokens, &states, Some(t.owner))?;
    if states.len() == 2 {
        d.out(VAULT_VALUE as u64, states[0].spk(), Some((ti as u16, tid)), "the units sent", None);
        d.out(kept, states[1].spk(), Some((ti as u16, tid)), "the rest, back to the holding's owner", None);
    } else {
        d.out(kept, states[0].spk(), Some((ti as u16, tid)), "the units sent (the whole holding)", None);
    }
    d.fund(p.funds, &p.change_to);
    Ok((d.finish()?, states))
}

/// The vault note an end of `u` units of `on` writes.
pub fn vault_note_of(on: &TokenPosition, u: i64) -> VaultNoteLive {
    on.vault_note(u)
}

/// The id a vault's output is born under in a deposit `b` (its output 2).
pub fn vault_id_of(b: &kaspa_consensus_core::tx::Transaction) -> Option<Hash> {
    b.outputs.get(2).and_then(|o| o.covenant.map(|c| c.covenant_id))
}
