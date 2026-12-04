//! A reserve on either side, the first piece, in the model (docs/DESIGN-RESERVE-EITHER-SIDE.md, section 9): the 249
//! bytes; an entry in each of the three cells (A behind, B behind, both behind) and both reserves' rows after it; an
//! end in each, its note applied (and the payee's note, and a claim where a reserve paid in part) and both reserves'
//! rows back to empty; every coin accounted for over random entries and ends; and the refusals of the form.

use kpf_protocol::bilateral::{rate_up, worth, BilateralTerms, Out, Outs, KIND_POSITION_CLOSE, KIND_POSITION_LIQUIDATE, PAY_MIN};
use kpf_protocol::cross::{XTerms, MARGIN_MAX, SIDE_A, SIDE_B};
use kpf_protocol::either::*;
use kpf_protocol::reserve::{Reserve, NOTE_MIN};

const KAS: i64 = 100_000_000;
/// The scale of the market: 10^8 base units a unit.
const SC: i64 = 100_000_000;
/// 10 KAS a unit.
const P10: i64 = 1_000_000_000;

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn range(&mut self, lo: i64, hi: i64) -> i64 {
        lo + (self.next() % ((hi - lo + 1) as u64)) as i64
    }
}

fn terms() -> XTerms {
    XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 }
}

fn tpl() -> BilateralTerms {
    BilateralTerms { t: terms(), market: [0x31; 32], committee: [0x32; 32], scale: SC, price_max: 100_000_000_000_000, dispute_period: 600, bond_bps: 1_000 }
}

fn key(n: u8) -> [u8; 32] {
    [n; 32]
}

fn reserve(owner: u8, held: i64) -> Reserve {
    let mut r = reserve_opened(terms(), key(owner), held, 1_000);
    r = r.seeded(&[owner ^ 0x55; 32], &tpl().committee);
    r
}

/// An order of side `way` (1 long, 2 short): behind `r` where given, else in the position with `margin`.
fn order(t: &BilateralTerms, owner: u8, r: Option<&Reserve>, way: i64, units: i64, limit: i64, margin: i64, takes: bool) -> EitherOrder {
    EitherOrder {
        tpl: t.hash(),
        owner: r.map(|r| r.owner).unwrap_or(key(owner)),
        sid: r.map(|r| r.sid).unwrap_or(NONE),
        direction: way + if takes { TAKES_BEHIND } else { 0 },
        left: units,
        price: limit,
        margin: if r.is_some() { BEHIND_LEAST } else { margin },
        tip: 0,
        counter_margin: 0,
        margin_cap: 0,
        min_fill: 0,
        expiry: 0,
    }
}

/// Coins: what each place holds or was paid, summed.
#[derive(Default, Debug)]
struct Ledger {
    keys: i64,
    appliers: i64,
    claims: i64,
}

/// One cell: entered, ended at the price `p` by `kind` on `side`, every note applied. Returns the coins before and after
/// (they are equal) and the two reserves after, asserting their rows empty.
fn cycle(behind_a: bool, behind_b: bool, n: i64, x: i64, p: i64, kind: i64, side: i64, held_a: i64, held_b: i64, margin_a: i64, margin_b: i64) -> Option<(i64, i64)> {
    let t = tpl();
    let ra = reserve(1, held_a);
    let rb = reserve(2, held_b);
    let long = order(&t, 1, behind_a.then_some(&ra), 1, n, x, margin_a, true);
    let short = order(&t, 2, behind_b.then_some(&rb), 2, n, x, margin_b, true);
    let m = either_match(&t, &long, long.value(), &short, short.value(), n, x).ok()?;
    let leg = t.leg(n, x);
    // The takes: each reserve behind a side takes the leg in its first empty row.
    let ra1 = if behind_a { take(&ra, SIDE_A, &leg, 0).ok()? } else { ra };
    let rb1 = if behind_b { take(&rb, SIDE_B, &leg, 0).ok()? } else { rb };
    if behind_a {
        assert_eq!(ra1.rows[0].net, n, "a reserve behind A is long the leg's units");
        assert_eq!(ra1.basis, worth(n, x, SC));
    }
    if behind_b {
        assert_eq!(rb1.rows[0].net, -n, "a reserve behind B is short the leg's units");
        assert_eq!(rb1.basis, -worth(n, x, SC));
    }
    let before = long.value() + short.value() + ra.held + rb.held;
    let mut coins = Ledger::default();
    // What the orders held and did not bring stays with their owners, or is the sender's (the tips).
    coins.keys += long.value() + short.value() - m.value;
    let pos = m.position.clone();
    let (st, _tk, e) = pos.ends_by(kind, side, &[p], 6_500, m.value).ok()?;
    assert!(st.bond > 0);
    // The statement applied: the note at the object's place, the due to the side in the position.
    let list = pos.end_outs(&e);
    let outs: Vec<Out> = list.list().to_vec();
    let sum: i64 = outs.iter().map(|o| o.value).sum();
    assert_eq!(sum, m.value, "an end pays out all the position holds");
    if let Some((_, d)) = e.due {
        coins.keys += d;
    }
    // The note applied to its reserve.
    let (r_note, other) = if e.note.sid == ra1.sid { (ra1, rb1) } else { (rb1, ra1) };
    let a = apply(&r_note, &e.note, std::slice::from_ref(&leg), e.note_value).expect("the end's note is applied");
    coins.keys += a.to_key;
    coins.appliers += a.to_applier;
    let mut r_note = a.reserve;
    let mut r_other = other;
    if let Some((pn, pv)) = a.payee_note {
        let b = apply(&r_other, &pn, std::slice::from_ref(&leg), pv).expect("the payee's note is applied");
        coins.appliers += b.to_applier;
        assert!(b.claim.is_none() && b.payee_note.is_none());
        r_other = b.reserve;
    }
    if let Some((cn, cv)) = a.claim {
        // A claim stays a note holding a note's least, owed by the reserve that wrote it.
        coins.claims += cv;
        assert_eq!(r_note.owed, cn.asked);
    }
    for r in [&r_note, &r_other] {
        assert!(r.rows.iter().all(|x| x.net == 0 && x.gross == 0), "every row is empty after the end");
        assert_eq!(r.basis, r.owed - r.claims.paid1, "what the legs were entered at is nothing after the end: the basis holds what is still owed on claims");
        assert_eq!(r.gross_sum(), 0);
    }
    let after = coins.keys + coins.appliers + coins.claims + r_note.held + r_other.held;
    assert_eq!(before, after, "every coin is accounted for");
    let _ = &mut r_note;
    Some((before, after))
}

#[test]
fn layout() {
    let t = tpl();
    let ra = reserve(1, 1_000 * KAS);
    let long = order(&t, 1, Some(&ra), 1, 10 * SC, P10, 0, true);
    let short = order(&t, 2, None, 2, 10 * SC, P10, 20 * KAS, true);
    let m = either_match(&t, &long, long.value(), &short, short.value(), 10 * SC, P10).expect("a match of A behind and B in the position");
    let mv = m.position.moving();
    assert_eq!(mv.len(), EITHER_MOVING_LEN);
    assert_eq!(&mv[..183], &m.position.x.moving()[..], "the first 183 bytes are a bilateral position's");
    assert_eq!(mv[183], 0x20);
    assert_eq!(&mv[184..216], &ra.sid[..], "A's reserve id at 184");
    assert_eq!(&mv[217..249], &[0u8; 32][..], "B in the position: 32 zero bytes at 217");
    assert_eq!(m.position.x.a_margin, 0, "a side behind has no margin");
    assert_eq!(m.position.x.count, 1 + K_A + K_B, "the count: one leg, both orders taking a side behind");
    assert_eq!((m.position.x.a_price, m.position.x.b_price), (0, MARGIN_MAX), "nothing promised where a side is behind");
    assert_eq!(m.value, 20 * KAS + BEHIND_LEAST, "B's margin and A's least");
    m.position.check().expect("the form's rules");
}

#[test]
fn cells_entered_and_ended() {
    // A behind, B in the position; the mirror; both behind: each closed by each side, at a gain to A and to B.
    for (ba, bb) in [(true, false), (false, true), (true, true)] {
        for side in [SIDE_A, SIDE_B] {
            for p in [P10 * 9 / 10, P10, P10 * 11 / 10] {
                cycle(ba, bb, 10 * SC, P10, p, KIND_POSITION_CLOSE, side, 1_000 * KAS, 1_000 * KAS, 20 * KAS, 20 * KAS).unwrap_or_else(|| panic!("cell ({ba}, {bb}) closed by {side} at {p}"));
            }
        }
    }
}

#[test]
fn random_entries_and_ends() {
    let mut g = Rng(0x5eed_e17e);
    let (mut done, mut refused) = (0, 0);
    for _ in 0..4_000 {
        let (ba, bb) = match g.range(0, 2) {
            0 => (true, false),
            1 => (false, true),
            _ => (true, true),
        };
        let n = g.range(1, 50) * SC / 10;
        let x = g.range(5, 20) * P10 / 10;
        let p = (x * g.range(70, 130) / 100).max(1);
        let kind = if g.range(0, 3) == 0 { KIND_POSITION_LIQUIDATE } else { KIND_POSITION_CLOSE };
        let side = g.range(1, 2);
        let (ha, hb) = (g.range(1, 400) * KAS / 4, g.range(1, 400) * KAS / 4);
        let w = worth(n, x, SC);
        let (ma, mb) = (rate_up(w, 500) + g.range(0, 10) * KAS / 10, rate_up(w, 500) + g.range(0, 10) * KAS / 10);
        match cycle(ba, bb, n, x, p, kind, side, ha, hb, ma.max(NOTE_MIN), mb.max(NOTE_MIN)) {
            Some(_) => done += 1,
            None => refused += 1,
        }
    }
    println!("random cycles: {done} ended and applied, {refused} refused by a rule (a gate, a liquidation not due, a side behind not liquidated)");
    assert!(done > 1_000, "{done}");
}

#[test]
fn winner_in_the_position() {
    // RE-2: A long in the position at the 5 % asked, B behind; the price 12 % up.
    let t = tpl();
    let rb = reserve(2, 1_000 * KAS);
    let n = 10 * SC;
    let w = worth(n, P10, SC);
    let long = order(&t, 1, None, 1, n, P10, rate_up(w, 500), true);
    let short = order(&t, 2, Some(&rb), 2, n, P10, 0, true);
    let m = either_match(&t, &long, long.value(), &short, short.value(), n, P10).expect("the match");
    let p = P10 * 112 / 100;
    assert!(m.position.ends_by(KIND_POSITION_LIQUIDATE, SIDE_A, &[p], 6_500, m.value).is_err(), "a winning side in the position is not liquidated");
    let (_, _, e) = m.position.ends_by(KIND_POSITION_CLOSE, SIDE_A, &[p], 6_500, m.value).expect("it closes by its own key while winning");
    assert_eq!(e.fee, 0, "for nothing");
    assert_eq!(e.note.asked, worth(n, p, SC) - w, "its whole gain is asked of B's reserve");
    assert_eq!(e.due.map(|d| d.1), Some(rate_up(w, 500)), "its margin back to its key");
    // Below its line it still closes, for the liquidation fee into the other side's reserve.
    let p = P10 * 96 / 100;
    let (_, _, e) = m.position.ends_by(KIND_POSITION_CLOSE, SIDE_A, &[p], 6_500, m.value).expect("a side in the position closes below its line");
    assert!(e.fee > 0 && e.note_value == BEHIND_LEAST + (w - worth(n, p, SC)) + e.fee, "its loss and the fee into B's reserve");
    // And B's key liquidates it below its maintenance less the tolerance.
    let p = P10 * 95 / 100;
    m.position.ends_by(KIND_POSITION_LIQUIDATE, SIDE_A, &[p], 6_500, m.value).expect("a losing side in the position is liquidated by the other's key");
    // A side behind is never liquidated.
    assert!(m.position.ends_by(KIND_POSITION_LIQUIDATE, SIDE_B, &[P10 * 2], 6_500, m.value).is_err());
}

#[test]
fn payee_rule() {
    // Both behind, A wins 10 KAS. B's reserve holds enough: into A's reserve with the leg. It does not: the part paid
    // into A's reserve with the leg, the rest a claim to A's key.
    let t = tpl();
    let n = 10 * SC;
    for (hb, full) in [(1_000 * KAS, true), (8 * KAS, false)] {
        let ra = reserve(1, 1_000 * KAS);
        let rb = reserve(2, hb);
        let long = order(&t, 1, Some(&ra), 1, n, P10, 0, true);
        let short = order(&t, 2, Some(&rb), 2, n, P10, 0, true);
        let m = either_match(&t, &long, long.value(), &short, short.value(), n, P10).expect("the match");
        let leg = t.leg(n, P10);
        let ra1 = take(&ra, SIDE_A, &leg, 0).expect("A's take");
        let rb1 = match take(&rb, SIDE_B, &leg, 0) {
            Ok(r) => r,
            // (The gate of a reserve that holds too little: the part case is shown on one that held enough at entry.)
            Err(_) => {
                let rich = Reserve { held: 1_000 * KAS, ..rb };
                Reserve { held: hb, ..take(&rich, SIDE_B, &leg, 0).expect("the take") }
            }
        };
        let p = P10 + P10 / 10;
        let (_, _, e) = m.position.ends_by(KIND_POSITION_CLOSE, SIDE_B, &[p], 6_500, m.value).expect("B closes");
        assert_eq!((e.note.sid, e.note.payee, e.note.key), (rb.sid, ra.sid, ra.owner), "the loser's note, paid into the winner's reserve, a claim to its key");
        let g = worth(n, p, SC) - worth(n, P10, SC);
        assert_eq!(e.note.asked, g);
        let a = apply(&rb1, &e.note, std::slice::from_ref(&leg), e.note_value).expect("B's note");
        let (pn, pv) = a.payee_note.expect("A's note, with the leg");
        assert_eq!(pn.sid, ra.sid);
        let b = apply(&ra1, &pn, std::slice::from_ref(&leg), pv).expect("A's note");
        assert_eq!(b.reserve.held, ra.held + a.paid + BEHIND_LEAST - NOTE_MIN, "A's reserve holds what was paid and its least less the applier's");
        if full {
            assert_eq!(a.paid, g);
            assert!(a.claim.is_none());
        } else {
            let (c, cv) = a.claim.expect("a claim");
            assert_eq!((c.payee, c.key, c.asked, cv), (ra.sid, ra.owner, g - a.paid, NOTE_MIN), "the rest, a claim owed to A's reserve");
            assert_eq!((a.reserve.owed, a.reserve.basis), (c.asked, c.asked));
            assert_eq!(owed_to(&b.reserve), c.asked, "counted in what A's reserve is owed");
            // Later B's reserve has coins: the claim is paid into A's reserve by a note of coins, and what it owes falls.
            let rich = Reserve { held: a.reserve.held + 100 * KAS, ..a.reserve };
            let k = apply(&rich, &c, &[], cv).expect("the claim applied");
            assert_eq!((k.to_key, k.paid, k.reserve.owed, k.reserve.basis), (0, c.asked, 0, 0));
            let (coins, v) = k.payee_note.expect("a note of coins");
            let m = apply(&b.reserve, &coins, &[], v).expect("the coins applied");
            assert_eq!((owed_to(&m.reserve), m.reserve.held), (0, b.reserve.held + c.asked));
        }
    }
}

#[test]
fn called_reserve() {
    let t = tpl();
    let mut rb = reserve(2, 1_000 * KAS);
    let leg = t.leg(10 * SC, P10);
    let rb1 = take(&rb, SIDE_B, &leg, 0).expect("the take");
    rb.called = 6_400;
    assert!(take(&rb, SIDE_B, &leg, 0).is_err(), "the take refuses a called reserve");
    // Under the call a note that asks the reserve pays nothing first: its whole ask is a claim, paid one share later.
    let rb2 = Reserve { called: 6_400, ..rb1 };
    let note = EitherNote { sid: rb.sid, root: root_of(&leg), side: SIDE_B, payee: NONE, key: key(1), asked: 5 * KAS };
    let a = apply(&rb2, &note, std::slice::from_ref(&leg), BEHIND_LEAST).expect("applied under the call");
    assert_eq!((a.to_key, a.claim.map(|(c, _)| c.asked), a.reserve.owed, a.reserve.basis), (0, Some(5 * KAS), 5 * KAS, 5 * KAS));
    assert!(a.reserve.rows.iter().all(|r| r.gross == 0));
    // A claim of a called reserve is not applied first come.
    let (c, cv) = a.claim.unwrap();
    assert!(apply(&a.reserve, &c, &[], cv).is_err());
}

/// A reserve of this form takes no statement (its dispute period is nothing); its owner withdraws while it backs no
/// leg and owes nothing.
#[test]
fn owner_withdraws_when_nothing_faces_it() {
    let t = tpl();
    let r = reserve(1, 100 * KAS);
    assert_eq!(r.dispute_period, 0);
    assert_eq!(withdrawn(&r, 40 * KAS).unwrap().held, 60 * KAS);
    assert!(withdrawn(&r, 101 * KAS).is_err(), "no more than it holds");
    let with_leg = take(&r, SIDE_A, &t.leg(10 * SC, P10), 0).unwrap();
    assert!(withdrawn(&with_leg, KAS).is_err(), "not while it backs a leg");
    assert!(withdrawn(&Reserve { owed: 1, ..r }, KAS).is_err(), "not while it owes a claim");
}

#[test]
fn refusals() {
    let t = tpl();
    let ra = reserve(1, 1_000 * KAS);
    let rb = reserve(2, 1_000 * KAS);
    let n = 10 * SC;
    let m = |l: &EitherOrder, s: &EitherOrder| either_match(&t, l, l.value(), s, s.value(), n, P10);
    let in_a = order(&t, 1, None, 1, n, P10, 20 * KAS, true);
    let in_b = order(&t, 2, None, 2, n, P10, 20 * KAS, true);
    let be_a = order(&t, 1, Some(&ra), 1, n, P10, 0, true);
    let be_b = order(&t, 2, Some(&rb), 2, n, P10, 0, true);
    assert!(m(&in_a, &in_b).is_err(), "two sides in the position are the 183-byte form's");
    assert!(m(&be_a, &be_b).is_ok() && m(&be_a, &in_b).is_ok() && m(&in_a, &be_b).is_ok());
    let coins_only = EitherOrder { direction: 2, ..in_b };
    assert!(coins_only.check().is_err(), "a side in the position of direction 1 or 2 is refused at its placement");
    assert!(m(&be_a, &coins_only).is_err(), "and at the match");
    let behind_coins_only = EitherOrder { direction: 2, ..be_b };
    assert!(behind_coins_only.check().is_ok(), "a side behind may ask for coins only");
    assert!(m(&be_a, &behind_coins_only).is_err(), "it does not face a side behind");
    assert!(m(&in_a, &behind_coins_only).is_ok(), "it faces a side in the position");
    let same = EitherOrder { sid: ra.sid, owner: key(2), ..be_b };
    assert!(m(&be_a, &same).is_err(), "two sides behind one reserve");
    let thin = EitherOrder { margin: BEHIND_LEAST - 1, ..be_b };
    assert!(m(&in_a, &thin).is_err(), "a side behind brings a least");
    // The gate: a reserve that holds too little takes no leg that raises its row's requirement.
    let poor = reserve(2, KAS / 10);
    assert!(take(&poor, SIDE_B, &t.leg(n, P10), 0).is_err());
    // Its form: a position of no side behind, or with a margin behind a reserve, is refused.
    let mut x = m(&be_a, &in_b).unwrap().position;
    x.x.a_margin = 1;
    assert!(x.check().is_err());
    // An end's outputs are rebuilt by KpfBiStateBehind: a note naming another reserve is refused when stated.
    let pos = m(&in_a, &be_b).unwrap();
    let (_, tk, e) = pos.position.ends_by(KIND_POSITION_CLOSE, SIDE_A, &[P10], 6_500, pos.value).unwrap();
    let bad = EitherNote { sid: ra.sid, ..e.note };
    let outs = Outs::of(&[Out { key: false, to: bad.hash(), value: e.note_value }]).unwrap();
    assert!(pos.position.state_refusal(KIND_POSITION_CLOSE, 6_500, &tk, &outs, SIDE_B, e.note.asked, &key(1), pos.value).is_some());
    let stray = Outs::of(&[Out { key: false, to: e.note.hash(), value: e.note_value }, Out { key: true, to: key(9), value: PAY_MIN }]).unwrap();
    assert!(pos.position.state_refusal(KIND_POSITION_CLOSE, 6_500, &tk, &stray, SIDE_B, e.note.asked, &key(1), pos.value).is_some(), "a payment to a key that is not the side in the position's");
}

/// The objects a folder keeps, read back (the watch's and the Indexer's): a reserve as a script shows it by its parts,
/// as opened and with a leg; each object's encoding read back to the same object and hash; a statement's note that is
/// not its first entry, or a note's leg not its root, refused.
#[test]
fn objects_read_back() {
    let t = tpl();
    let ra = reserve(1, 300 * KAS);
    let parts = |r: &Reserve| reserve_of_parts(&r.terms(), &r.rows_bytes(), &r.books_head(), &r.moving());
    assert_eq!(parts(&ra), Some(ra), "a reserve read from the parts a script shows");
    assert_eq!(reserve_opened_of(&ra.terms(), &ra.moving()), Some(ra), "as KpfResOpenBilateral writes it");
    let long = order(&t, 1, Some(&ra), 1, 10 * SC, P10, 0, true);
    let short = order(&t, 2, None, 2, 10 * SC, P10, 20 * KAS, true);
    let m = either_match(&t, &long, BEHIND_LEAST, &short, 20 * KAS, 10 * SC, P10).expect("a match");
    let p = m.position.clone();
    let taken = take(&ra, SIDE_A, &p.x.legs[0], 0).expect("a take");
    assert_eq!(parts(&taken), Some(taken), "with a leg in a row");
    assert_eq!(parts(&Reserve { held: 7, ..taken }).map(|r| r.held), Some(7));
    let mut bad = taken.books_head();
    bad[9] = 0x07;
    assert_eq!(reserve_of_parts(&taken.terms(), &taken.rows_bytes(), &bad, &taken.moving()), None, "books not written as pushes");
    assert_eq!(reserve_of_parts(&taken.terms(), &taken.rows_bytes()[1..], &taken.books_head(), &taken.moving()), None, "rows of another length");
    let (st, tk, e) = p.ends_by(KIND_POSITION_CLOSE, SIDE_B, &[P10 * 11 / 10], 6_500, p.pot()).expect("a close");
    let on = p.bound(KIND_POSITION_CLOSE, SIDE_B, 6_500);
    let objs = [
        EitherObj::Reserve { r: taken, seed: [5; 32] },
        EitherObj::Order(long),
        EitherObj::Position(p.clone()),
        EitherObj::Statement { on: on.clone(), st, said: tk.said(), note: e.note },
        EitherObj::Pointed { on: on.clone(), q: kpf_protocol::thin::Pointed { st, disputer: key(9), point: 2 }, said: tk.said(), note: e.note },
        EitherObj::Note { n: e.note, legs: vec![p.x.legs[0]], fees: vec![] },
        EitherObj::Note { n: EitherNote { sid: ra.sid, root: NONE, side: 0, payee: NONE, key: key(2), asked: KAS }, legs: vec![], fees: vec![] },
    ];
    for o in &objs {
        let b = o.encode();
        assert_eq!(b[0], EITHER_OBJ_TAG);
        assert_eq!(EitherObj::decode(&b[1..]).ok().as_ref(), Some(o), "{}", o.kind());
        let x = kpf_protocol::bilateral::BilateralObj::Either(o.clone());
        assert_eq!(kpf_protocol::bilateral::BilateralObj::decode(&x.encode()).ok().map(|y| y.hash()), Some(o.hash()));
    }
    let other = EitherNote { asked: e.note.asked + 1, ..e.note };
    let wrong = EitherObj::Statement { on, st, said: tk.said(), note: other }.encode();
    assert!(EitherObj::decode(&wrong[1..]).is_err(), "a note that is not the statement's first entry");
    let stray = EitherObj::Note { n: e.note, legs: vec![kpf_protocol::cross::XLeg { size: 3, ..p.x.legs[0] }], fees: vec![] }.encode();
    assert!(EitherObj::decode(&stray[1..]).is_err(), "a leg that is not the note's root");
}
