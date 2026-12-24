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
        fee: 0,
        first: 0,
        seed: [0; 8],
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
    // (Review IR5-3: a side's own close whose note asks the other side's reserve more than the position holds shows it.)
    let shown = pos.end_shows(kind, side, &[p], 6_500, m.value).map(|ns| if ns == SIDE_A { ra1 } else { rb1 });
    let (st, _tk, e) = match shown {
        Some(r) => pos.ends_by_shown(kind, side, &[p], 6_500, m.value, &r),
        None => pos.ends_by(kind, side, &[p], 6_500, m.value),
    }
    .ok()?;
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
        assert_eq!(r.basis, r.owed - r.claims.paid1 - r.claims.paid2, "what the legs were entered at is nothing after the end: the basis holds what is still owed on claims");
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
    // (The births, docs/DESIGN-LAYOUT-W3.md, "As built, build BIRTH": each side's of its order's seed and its output's
    // landing, here not known and taken as nothing; a side behind is born of its own order alike.)
    use kpf_protocol::bilateral::side_birth;
    assert_eq!(m.position.x.birth, [side_birth(&long.seed, 0), side_birth(&short.seed, 0)], "each side's of its order's seed and landing");
    let born = m.clone().born([long.seed, short.seed], [7_001, 7_002]);
    assert_eq!(born.position.x.birth, [side_birth(&long.seed, 7_001), side_birth(&short.seed, 7_002)], "at the landings known");
    let h = kpf_protocol::committee::blake2b(&[&[0x08u8][..], &long.seed[..], &[0x08], &kpf_protocol::state::sm8(7_001)].concat());
    assert_eq!(born.position.x.birth[0][..], h[..8], "A's: the first 8 bytes of blake2b of its seed and its landing, each a pushed number");
    let reseeded = kpf_protocol::either::EitherOrder { seed: *b"another ", ..long };
    let m2 = either_match(&t, &reseeded, reseeded.value(), &short, short.value(), 10 * SC, P10).expect("the same match, A's seed another");
    assert_eq!(m2.position.x.birth[1], m.position.x.birth[1], "A's seed moves B's birth not");
    assert_ne!(m2.position.x.birth[0], m.position.x.birth[0], "A's seed moves A's birth");
    assert_eq!(&born.position.moving()[138..156], &kpf_protocol::bilateral::birth_bytes(&born.position.x.birth)[..], "at 138..156, two pushed numbers");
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
    assert_eq!(m.position.end_shows(KIND_POSITION_CLOSE, SIDE_A, &[p], 6_500, m.value), Some(SIDE_B), "its note asks B's reserve more than the position holds: shown (review IR5-3)");
    let (_, _, e) = m.position.ends_by_shown(KIND_POSITION_CLOSE, SIDE_A, &[p], 6_500, m.value, &rb).expect("it closes by its own key while winning");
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
    // Both behind, A wins 10 KAS. B's reserve holds enough: into A's reserve with the leg. It does not: the leg's floor
    // paid at once (rebuild D), B's reserve called, A's leg out at once, the rest of the gain a claim owed to A's reserve.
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
            assert!(a.claim.is_none() && a.reserve.called == 0);
        } else {
            let (c, cv) = a.claim.expect("a claim");
            assert_eq!((a.paid, a.reserve.called), (5 * KAS, CALLED), "a note it cannot pay calls B's reserve: its leg's floor paid at once (rebuild D)");
            assert_eq!((c.payee, c.key, c.asked, cv), (ra.sid, ra.owner, g - 5 * KAS, NOTE_MIN), "the rest of the gain, a claim owed to A's reserve");
            assert_eq!((a.reserve.owed, a.reserve.basis), (c.asked, c.asked));
            assert_eq!(owed_to(&b.reserve), c.asked, "counted in what A's reserve is owed");
            // Later B's owner adds coins and its reserve is brought back: the claim is paid whole into A's reserve by a
            // note of coins, and what it owes falls.
            let rich = Reserve { held: a.reserve.held + 100 * KAS, ..a.reserve };
            assert!(apply(&rich, &c, &[], cv).is_err(), "a claim of a called reserve is not paid first come");
            let rich = brought_back(&Reserve { called: 5_000, ..rich }).expect("brought back: it holds what its claims ask");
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
    // Under the call a note that asks the reserve is paid its leg's floor at once (rebuild D), and the rest is a claim,
    // paid its part by the level later.
    let rb2 = Reserve { called: CALLED, ..rb1 };
    let note = EitherNote { sid: rb.sid, root: root_of(&leg), side: SIDE_B, payee: NONE, key: key(1), asked: 8 * KAS };
    let a = apply(&rb2, &note, std::slice::from_ref(&leg), BEHIND_LEAST).expect("applied under the call");
    assert_eq!((a.to_key, a.claim.map(|(c, _)| c.asked), a.reserve.owed, a.reserve.basis), (5 * KAS, Some(3 * KAS), 3 * KAS, 3 * KAS));
    let within = apply(&rb2, &EitherNote { asked: 5 * KAS, ..note }, std::slice::from_ref(&leg), BEHIND_LEAST).expect("applied under the call");
    assert_eq!((within.to_key, within.claim.is_none()), (5 * KAS, true), "a note within its floor is paid whole, called or not");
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
    // (One book a market, docs/DESIGN-ONE-BOOK.md: a side in the position of direction 1 or 2 is placed; it faces a side
    // in the position alone, so the match of a side behind refuses it, and `KpfOrderMatch` takes it.)
    assert!(coins_only.check().is_ok(), "a side in the position of direction 1 or 2 is placed");
    assert!(m(&be_a, &coins_only).is_err(), "and refused at the match of a side behind");
    assert!(kpf_protocol::bilateral::bilateral_match(&t, &in_a.in_position().unwrap(), in_a.value(), &coins_only.in_position().unwrap(), coins_only.value(), n, P10).is_ok(), "two sides in the position meet at KpfOrderMatch");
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
    assert!(pos.position.state_refusal(KIND_POSITION_CLOSE, 6_500, &tk, &outs, SIDE_B, e.note.asked, &key(1), pos.value, None).is_some());
    let stray = Outs::of(&[Out { key: false, to: e.note.hash(), value: e.note_value }, Out { key: true, to: key(9), value: PAY_MIN }]).unwrap();
    assert!(pos.position.state_refusal(KIND_POSITION_CLOSE, 6_500, &tk, &stray, SIDE_B, e.note.asked, &key(1), pos.value, None).is_some(), "a payment to a key that is not the side in the position's");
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

// ---------------------------------------------------------------- the call, written again

/// A book against R (owner 2, behind side B, short) of `asks.len()` positions, each against a side in the position
/// (owner 1, long 10 at 10 with 30 KAS): each position's end at its own price, and what its note asks of R.
fn short_book(held: i64, prices: &[i64]) -> (Reserve, Vec<(Either, EitherEnd)>) {
    let t = tpl();
    let n = 10 * SC;
    let mut r = reserve(2, 1_000 * KAS);
    let mut v = vec![];
    for p in prices {
        let long = order(&t, 1, None, 1, n, P10, 30 * KAS, true);
        let short = order(&t, 2, Some(&r), 2, n, P10, 0, true);
        let m = either_match(&t, &long, long.value(), &short, short.value(), n, P10).expect("a match");
        r = take(&r, SIDE_B, &t.leg(n, P10), 0).expect("the take");
        let (_, _, e) = m.position.ends_by_shown(KIND_POSITION_CLOSE, SIDE_A, &[*p], 6_500, m.value, &r).expect("A closes at the market, showing R");
        v.push((m.position, e));
    }
    (Reserve { held, ..r }, v)
}

/// Called by a fact: a note it can pay whole, with what the rest of its row on the leg's side asks beyond those rows'
/// floors at the note's own move, leaves the reserve uncalled; the first that asks more than it holds free of its
/// floors and its claims, or whose own move asks more than that (rebuild C, E4 (4b); rebuild D, 4.2), is paid its leg's
/// floor at once and the rest is a claim, and the reserve is called; under the call every note is paid its floor and
/// the rest is a claim; brought back once it holds what its claims ask and its floors (and not before), each claim then
/// paid whole, and its owner withdraws once it owes nothing and backs nothing.
#[test]
fn called_by_its_note() {
    let leg = tpl().leg(10 * SC, P10);
    // Asks of 1, 30, 5 and 10 KAS (the price at 10.1, 13, 10.5 and 11); four legs keep 20 KAS of floors; R holds 40.
    let (r, ends) = short_book(40 * KAS, &[P10 * 101 / 100, P10 * 13 / 10, P10 * 105 / 100, P10 * 11 / 10]);
    assert_eq!(r.floors(), 20 * KAS);
    let asks: Vec<i64> = ends.iter().map(|(_, e)| e.note.asked).collect();
    assert_eq!(asks, vec![KAS, 30 * KAS, 5 * KAS, 10 * KAS]);
    // 1 KAS first: the 30 units its row keeps short would ask 3 KAS at that move, within their floors (15).
    let a1 = apply(&r, &ends[0].1.note, std::slice::from_ref(&leg), ends[0].1.note_value).unwrap();
    assert_eq!((a1.paid, a1.reserve.called, a1.claim.is_none()), (KAS, 0, true), "paid whole");
    // 30 KAS: R would hold 0.6 free after it, beyond 10 of floors, where the 20 units left would ask 60 at that move, 50
    // beyond their floors (as built before rebuild C: paid, first come).
    let a2 = apply(&a1.reserve, &ends[1].1.note, std::slice::from_ref(&leg), ends[1].1.note_value).unwrap();
    let (c2, v2) = a2.claim.unwrap();
    assert_eq!((a2.paid, a2.reserve.called, c2.asked, a2.reserve.owed), (5 * KAS, CALLED, 25 * KAS, 25 * KAS), "its own move calls R: its floor paid, the rest a claim");
    let a3 = apply(&a2.reserve, &ends[2].1.note, std::slice::from_ref(&leg), ends[2].1.note_value).unwrap();
    assert_eq!((a3.paid, a3.claim.is_none(), a3.reserve.called), (5 * KAS, true, CALLED), "under the call a note within its floor is paid whole");
    let a4 = apply(&a3.reserve, &ends[3].1.note, std::slice::from_ref(&leg), ends[3].1.note_value).unwrap();
    let (c4, v4) = a4.claim.unwrap();
    assert_eq!((a4.paid, c4.asked, a4.reserve.owed), (5 * KAS, 5 * KAS, 30 * KAS), "under the call: its floor, the rest a claim");
    let r4 = a4.reserve;
    assert!(r4.rows.iter().all(|x| x.gross == 0) && r4.floors() == 0);
    assert!(brought_back(&Reserve { called: 5_000, ..r4 }).is_err(), "27.2 KAS held for 30 owed: not brought back");
    assert!(withdrawn(&r4, KAS).is_err(), "called: nothing withdrawn");
    let r5 = brought_back(&Reserve { called: 5_000, held: r4.held + 4 * KAS, ..r4 }).expect("its owner adds 4 KAS: brought back by anyone");
    assert_eq!((r5.called, r5.cr(), r5.calls()), (0, 30 * KAS, 1));
    let k2 = apply(&r5, &c2, &[], v2).expect("a claim of a reserve brought back");
    assert_eq!((k2.paid, k2.claim.is_none()), (25 * KAS, true), "paid whole");
    let k4 = apply(&k2.reserve, &c4, &[], v4).unwrap();
    assert_eq!((k4.paid, k4.reserve.owed, k4.reserve.basis, k4.reserve.called, k4.reserve.cr()), (5 * KAS, 0, 0, 0, 0));
    assert!(withdrawn(&k4.reserve, k4.reserve.held).is_ok(), "owing nothing and backing nothing: withdrawn");
}

/// A healthy reserve is called by nobody, at any cost: over random books, an adversary sends, in any order, every
/// transition the model takes of anyone but the reserve's owner (a stranger's close of its positions, refused while it
/// is not called; each note applied, interleaved with notes asking nothing and the owner's additions; a claim it never
/// wrote, refused): a reserve that holds what its notes ask at the market's prices is never called. And a short reserve
/// is called by the first note it cannot pay, in whatever order its notes come, and cannot avoid it. (Rebuild D: a
/// healthy reserve holds its floors; a short book's notes ask more than their floors.)
#[test]
fn a_healthy_reserve_is_never_called() {
    let mut g = Rng(0x0ca1_1edb);
    let leg = tpl().leg(10 * SC, P10);
    let (mut healthy, mut short) = (0, 0);
    for _ in 0..600 {
        let k = g.range(1, 6) as usize;
        // (One price of the market for the book, as at one grid time: rebuild C's call by a note's own move reads the
        // rest of its row at that note's move, E4 (4b).)
        let is_healthy = g.range(0, 1) == 0;
        // (A short book asks more than its floors: rebuild D pays a note within its floor whole, called or not.)
        let price = P10 * if is_healthy { g.range(95, 160) } else { g.range(120, 160) } / 100;
        let prices: Vec<i64> = vec![price; k];
        let (r0, ends) = short_book(KAS, &prices);
        let total: i64 = ends.iter().map(|(_, e)| e.note.asked).sum();
        // (What each note holds beyond the applier's least comes in: a short reserve is one that, with it, holds less.)
        let comes: i64 = ends.iter().map(|(_, e)| e.note_value - NOTE_MIN).sum();
        // (A reserve holds its floors: rebuild D's take asks them.)
        let held = if is_healthy { total.max(r0.floors()) + g.range(0, 20) * KAS / 10 } else { total - comes - g.range(1, 30) * KAS / 10 };
        if !is_healthy && (held < 0 || total == 0) {
            continue;
        }
        let mut r = Reserve { held, ..r0 };
        let mut order: Vec<usize> = (0..k).collect();
        for i in (1..k).rev() {
            order.swap(i, g.range(0, i as i64) as usize);
        }
        let mut free_before_call = true;
        for &i in &order {
            let (pos, e) = &ends[i];
            // The adversary's other doors, each refused or harmless.
            let stranger = pos.closed_by_anyone(SIDE_B, &[P10 * 3], 6_500, pos.pot(), key(9), &r);
            assert_eq!(stranger.is_ok(), r.called != 0, "a stranger closes a position of a reserve only once it is called");
            let forged = EitherNote { sid: r.sid, root: NONE, side: 0, payee: NONE, key: key(9), asked: KAS };
            assert!(apply(&r, &forged, &[], NOTE_MIN).map(|a| a.paid == 0).unwrap_or(true), "a claim it never wrote: counted nowhere, nothing paid");
            if g.range(0, 3) == 0 {
                let nothing = EitherNote { asked: 0, ..e.note };
                let a0 = apply(&r, &nothing, std::slice::from_ref(&leg), e.note_value).unwrap();
                assert_eq!(a0.reserve.called, r.called, "a note asking nothing calls nobody");
            }
            // (Rebuild D: free is beyond the floors left after the leg; the move counts each row beyond its floors; a note
            // that calls is paid its leg's floor.)
            let fl = floor_out(&r.t, SIDE_B, &leg, None).unwrap();
            let left = leave(&r, SIDE_B, &leg).unwrap().0;
            let f_after = if left.gross_sum() == 0 { 0 } else { (r.floors() - fl).max(0) };
            let held_after = r.held + e.note_value - NOTE_MIN;
            let free = held_after - r.owed - f_after;
            let a = apply(&r, &e.note, std::slice::from_ref(&leg), e.note_value).unwrap();
            let own_move = own_move_calls(&Reserve { held: held_after, ..left }.with_floors(f_after), SIDE_B, &leg, e.note.asked);
            if r.called == 0 && (e.note.asked > free || own_move) && e.note.asked > fl {
                assert_eq!((a.paid, a.reserve.called), (fl, CALLED), "the note it cannot pay calls it: its floor paid");
                free_before_call = false;
            } else if r.called == 0 {
                assert_eq!((a.paid, a.reserve.called), (e.note.asked, 0), "paid whole while it can");
            }
            r = a.reserve;
            if is_healthy && g.range(0, 4) == 0 {
                r.held += KAS;
            }
        }
        if is_healthy {
            assert!(free_before_call && r.called == 0, "a healthy reserve is never called");
            healthy += 1;
        } else {
            assert!(r.called != 0, "a short reserve is called once its notes are applied, in any order");
            short += 1;
        }
    }
    println!("a healthy reserve never called: {healthy} books; a short one always called: {short}");
    assert!(healthy > 200 && short > 200);
}

/// A claim's part does not depend on the order claims are paid: over random called reserves with empty rows, claims of
/// random asks and floors paid and swept in random orders each receive their part by floor weight (the water level
/// `L` at which `sum min(ask, L x floor)` is what the reserve holds for them), less a part below a note's least that a
/// sweep writes off, and the call ends with the last. (Rebuild D, 4.4: by floor, not by ask. As built after T41-6 a claim
/// ended early raised the share of every claim paid after it: three claims of 50 KAS on 75 KAS were paid 25, 30 and
/// 20; at equal floors a claim ended by its key still takes the same part as the others.)
#[test]
fn shares_whatever_the_order() {
    let mut g = Rng(0x5a4e_0f0d);
    let shares = |claims: &[(i64, i64)], held: i64, order: &[(usize, bool)]| -> Vec<i64> {
        let owed: i64 = claims.iter().map(|c| c.0).sum();
        let eu: i64 = claims.iter().map(|c| c.1).sum();
        let mut r = Reserve { held, owed, basis: owed, called: CALLED, ..reserve(2, 0) }.with_level(eu, 0, 0);
        let mut c: Vec<Option<EitherNote>> = claims.iter().enumerate().map(|(i, (a, e))| Some(claim_with(r.sid, 0, NONE, key(10 + i as u8), *a, claim_root(*e, false, 0)))).collect();
        let mut got = vec![0i64; claims.len()];
        // (Then three passes unsigned: parts, and the sweep of what is below a least where it may; then each left ended by
        // its key: a part below a least waits while another claim not counted whole could raise its level.)
        let tail: Vec<(usize, bool)> = (0..3 * claims.len()).map(|j| (j % claims.len(), false)).chain((0..claims.len()).map(|j| (j, true))).collect();
        for &(i, by_key) in order.iter().chain(tail.iter()) {
            let Some(cl) = c[i] else { continue };
            let sp = if by_key { share_ended(&r, &cl, NOTE_MIN) } else { share_paid(&r, &cl, NOTE_MIN) };
            let Ok(sp) = sp else { continue };
            got[i] += sp.paid;
            r = sp.reserve;
            c[i] = sp.again;
        }
        assert!(c.iter().all(|x| x.is_none()), "every claim paid, ended or swept");
        assert_eq!((r.called, r.owed, r.claims.paid1, r.claims.paid2, r.eu(), r.cr()), (0, 0, 0, 0, 0, 0), "the call ends with its last claim");
        got
    };
    assert_eq!(shares(&[(50 * KAS, 5 * KAS); 3], 75 * KAS, &[(0, true), (1, false), (2, false)]), vec![25 * KAS; 3]);
    // The water level: the largest `L` (a fraction over the floors) with `sum min(a, L e) <= held`.
    let level_parts = |claims: &[(i64, i64)], held: i64| -> Vec<i64> {
        let owed: i64 = claims.iter().map(|c| c.0).sum();
        if held >= owed {
            return claims.iter().map(|c| c.0).collect();
        }
        let (mut lo, mut hi) = (0f64, claims.iter().map(|(a, e)| *a as f64 / (*e).max(1) as f64).fold(0.0, f64::max));
        for _ in 0..200 {
            let m = (lo + hi) / 2.0;
            let sum: f64 = claims.iter().map(|(a, e)| (*a as f64).min(m * *e as f64)).sum();
            if sum <= held as f64 { lo = m } else { hi = m }
        }
        claims.iter().map(|(a, e)| (*a as f64).min(lo * *e as f64) as i64).collect()
    };
    for _ in 0..800 {
        let k = g.range(1, 8) as usize;
        let claims: Vec<(i64, i64)> = (0..k).map(|_| (g.range(1, 4_000) * KAS / 100, g.range(1, 200) * KAS / 10)).collect();
        let owed: i64 = claims.iter().map(|c| c.0).sum();
        let held = g.range(0, owed * 12 / 10);
        let mut order: Vec<(usize, bool)> = vec![];
        for _ in 0..3 {
            for i in 0..k {
                order.push((i, false));
            }
        }
        for i in (1..order.len()).rev() {
            order.swap(i, g.range(0, i as i64) as usize);
        }
        let got = shares(&claims, held, &order);
        let plain: Vec<(usize, bool)> = (0..k).rev().map(|i| (i, false)).collect();
        let other = shares(&claims, held, &plain);
        let want = level_parts(&claims, held);
        for i in 0..k {
            assert!((got[i] - other[i]).abs() <= 2_001, "claim {i}: the order moves its part by no more than the rounding: {} against {}", got[i], other[i]);
            assert!(got[i] <= want[i] + 2 * k as i64 + 2 && got[i] >= want[i] - 2_001 - want[i] / 1_000_000, "claim {i} (ask {}, floor {}): its part by the level {}, or below it by the rounding, paid {}", claims[i].0, claims[i].1, want[i], got[i]);
        }
    }
}

/// The sweep: a part below a note's least that does not make its claim whole ends the claim, unsigned, only where no row
/// has a unit, nothing is owed to the reserve, and the claim is counted whole or the last not counted whole (its level is
/// then final); before that its key ends it, taking its part. The payee of a claim to a reserve counts the whole claim
/// ended.
#[test]
fn the_sweep() {
    let r = Reserve { held: KAS, owed: 100 * KAS, basis: 100 * KAS, called: CALLED, ..reserve(2, 0) }.with_level(50 * KAS, 0, 0);
    let mut claims: Vec<EitherNote> = (0..10).map(|i| claim_with(r.sid, 0, NONE, key(10 + i), 10 * KAS, claim_root(5 * KAS, false, 0))).collect();
    let owed_to_it = Reserve { cooldown: KAS, ..r };
    assert!(share_paid(&owed_to_it, &claims[0], NOTE_MIN).is_err(), "still owed: a part below a least waits");
    assert!(share_paid(&r, &claims[0], NOTE_MIN).is_err(), "nine other claims not counted whole: the first is not swept");
    let mut r = r;
    let last = claims.pop().unwrap();
    for c in claims.drain(..) {
        let sp = share_ended(&r, &c, NOTE_MIN).expect("ended by its key");
        assert_eq!((sp.paid, sp.to_key, sp.again, sp.by_key), (KAS / 10, KAS / 10 + NOTE_MIN, None, true));
        r = sp.reserve;
    }
    assert_eq!(r.eu(), 5 * KAS, "the last claim's floor alone");
    let sp = share_paid(&r, &last, NOTE_MIN).expect("the last swept, unsigned");
    assert_eq!((sp.paid, sp.to_key, sp.again, sp.by_key), (KAS / 10, KAS / 10 + NOTE_MIN, None, false));
    r = sp.reserve;
    assert_eq!((r.called, r.owed, r.held), (0, 0, 0), "every sompi to the claims, the call ended");
    let to_reserve = claim_with(r.sid, 0, [7; 32], key(10), 10 * KAS, claim_root(5 * KAS, false, 0));
    let r2 = Reserve { held: KAS / 10, owed: 10 * KAS, basis: 10 * KAS, called: CALLED, ..r }.with_level(5 * KAS, 0, 0);
    let sp = share_paid(&r2, &to_reserve, NOTE_MIN).expect("swept into the payee");
    let (coins, v) = sp.coins.unwrap();
    assert_eq!((coins.sid, coins.asked, v), ([7; 32], 10 * KAS, KAS / 10 + NOTE_MIN), "the part, and the whole claim off what the payee counts it is owed");
}

/// An early sweep is refused (rebuild D, 4.4, as built): X's claim asks 1 KAS on a floor of 90 (a leg that gained just
/// beyond its floor), Y's asks 25 on a floor of 5, and the reserve holds 3 KAS for them. At the level 3 / 95, Y's part
/// (0.158) is below a note's least; swept then, Y would lose what counting X whole gives it, and that would fall to the
/// reserve's owner at the call's end. So Y waits; X is paid its 1 KAS whole and counted whole; Y is then due 2 KAS.
#[test]
fn an_early_sweep_refused() {
    let r = Reserve { held: 3 * KAS, owed: 26 * KAS, basis: 26 * KAS, called: CALLED, ..reserve(2, 0) }.with_level(95 * KAS, 0, 0);
    let x = claim_with(r.sid, 0, NONE, key(10), KAS, claim_root(90 * KAS, false, 0));
    let y = claim_with(r.sid, 0, NONE, key(11), 25 * KAS, claim_root(5 * KAS, false, 0));
    assert_eq!(r.level_of(5 * KAS), 15_789_473, "Y's part at the level: 0.158");
    let err = share_paid(&r, &y, NOTE_MIN).expect_err("not swept");
    assert!(err.to_string().contains("may still raise its level"), "{err}");
    let sx = share_paid(&r, &x, NOTE_MIN).expect("X paid whole");
    assert_eq!((sx.paid, sx.again, sx.reserve.eu(), sx.reserve.cr()), (KAS, None, 5 * KAS, KAS), "X counted whole: its floor leaves Eu, its ask joins Cr");
    let sy = share_paid(&sx.reserve, &y, NOTE_MIN).expect("Y's part");
    assert_eq!(sy.paid, 2 * KAS, "Y's part after X is counted whole");
    let r3 = sy.reserve;
    let sy2 = share_paid(&r3, &sy.again.unwrap(), NOTE_MIN).expect("Y, the last not counted whole, swept");
    assert_eq!((sy2.paid, sy2.reserve.called, sy2.reserve.held), (0, 0, 0));
}

/// Two claims to reserves below a note's least, neither counted whole, wait for each other (no key ends a claim to a
/// reserve): each is swept once the reserve and it are thirty days old, and the call ends.
#[test]
fn claims_to_reserves_swept_at_thirty_days() {
    let r = Reserve { held: KAS / 10, owed: 20 * KAS, basis: 20 * KAS, called: CALLED, ..reserve(2, 0) }.with_level(10 * KAS, 0, 0);
    let c1 = claim_with(r.sid, 0, [7; 32], NONE, 10 * KAS, claim_root(5 * KAS, false, 0));
    let c2 = claim_with(r.sid, 0, [8; 32], NONE, 10 * KAS, claim_root(5 * KAS, false, 0));
    let c1 = EitherNote { key: key(10), ..c1 };
    let c2 = EitherNote { key: key(11), ..c2 };
    assert!(share_paid(&r, &c1, NOTE_MIN).is_err() && share_paid(&r, &c2, NOTE_MIN).is_err(), "each waits for the other");
    assert!(share_ended(&r, &c1, NOTE_MIN).is_err(), "no key ends a claim to a reserve");
    let s1 = share_paid_at(&r, &c1, NOTE_MIN, STALE_DAA, None).expect("thirty days old: swept");
    assert_eq!((s1.paid, s1.age), (KAS / 20, STALE_DAA));
    let s2 = share_paid(&s1.reserve, &c2, NOTE_MIN).expect("the last not counted whole: swept");
    assert_eq!((s2.paid, s2.reserve.called), (KAS / 20, 0), "the call ends");
}

/// A stranger's close: of a side behind a called reserve only, showing that reserve; the end is the side's own close at
/// its price, the answer's rule the same whoever states it.
#[test]
fn a_stranger_closes_a_called_reserves_position() {
    let (r, ends) = short_book(KAS, &[P10 * 12 / 10]);
    let (pos, _) = &ends[0];
    let called = Reserve { called: CALLED, ..r };
    let p = P10 * 12 / 10;
    assert!(pos.closed_by_anyone(SIDE_B, &[p], 6_500, pos.pot(), key(9), &r).is_err(), "not while the reserve is not called");
    let other = Reserve { called: CALLED, ..reserve(3, KAS) };
    assert!(pos.closed_by_anyone(SIDE_B, &[p], 6_500, pos.pot(), key(9), &other).is_err(), "another reserve shown");
    assert!(pos.closed_by_anyone(SIDE_A, &[p], 6_500, pos.pot(), key(9), &called).is_err(), "a side in the position is closed by its own key");
    // (Rebuild C, review IR4-5: the side's own close may show the reserve its note asks, here its own: the bond the base.)
    let (own_st, _, _) = pos.closed_by_anyone(SIDE_B, &[p], 6_500, pos.pot(), called.owner, &called).expect("the side's own close showing its note's reserve");
    assert_eq!(own_st.bond, pos.ends_by(KIND_POSITION_CLOSE, SIDE_B, &[p], 6_500, pos.pot()).unwrap().0.bond, "its own reserve's note: the base bond");
    let (st, tk, e) = pos.closed_by_anyone(SIDE_B, &[p], 6_500, pos.pot(), key(9), &called).expect("anyone closes it");
    let (_, _, own) = pos.ends_by(KIND_POSITION_CLOSE, SIDE_B, &[p], 6_500, pos.pot()).unwrap();
    assert_eq!(e, own, "the side's own close at that price");
    // (Its bond takes what its note asks of the called reserve, not the stater's: docs/DESIGN-IR-CORRECTIONS.md E2; no
    // more than that reserve, shown, holds: rebuild C, review IR4-5.)
    assert_eq!((st.stater_key, st.bond), (key(9), pos.bond_of_end_shown(KIND_POSITION_CLOSE, SIDE_B, e.note.side, e.note.asked, &key(9), Some(called.held))));
    assert!(st.bond < pos.bond_of_end(KIND_POSITION_CLOSE, SIDE_B, e.note.side, e.note.asked, &key(9)), "less than the nominal ask stakes");
    assert!(st.bond >= pos.x.bond_of(SIDE_B));
    let on = pos.bound(KIND_POSITION_CLOSE, SIDE_B, 6_500);
    assert!(on.end_right(KIND_POSITION_CLOSE, &tk, &key(9), &st.outs, st.held), "its end is answered right");
    // Disputed at its price by the side it would hurt: at the market's 1.2 the end stands; said at 2 it is wrong there.
    assert_eq!(on.wrong_point(KIND_POSITION_CLOSE, &tk, &key(9), &st.outs, st.held, &[p]), None);
    let (st2, tk2, _) = pos.closed_by_anyone(SIDE_B, &[P10 * 2], 6_500, pos.pot(), key(9), &called).unwrap();
    assert_eq!(on.wrong_point(KIND_POSITION_CLOSE, &tk2, &key(9), &st2.outs, st2.held, &[p]), Some(2), "a false price is wrong at its point");
}

// ---------------------------------------------------------------- rebuild D: the floors and the level

// docs/DESIGN-RESERVE-SOUND.md, section 11.1: the model of rebuild D. A book of one reserve R and the sides that face
// it (each in its position, R behind the other side), run through the model's take, payer and call's pay. Every number
// of section 7's rebuild D column is computed here to the sompi; the tests at the engine are
// `auditIR7_rebuildD.rs`'s.

use kpf_protocol::cross::XLeg;

/// A side facing R: its leg (A long in it), the side R backs (`SIDE_B`: R short, the side long in the position), its
/// key and its margin in the position; whether its leg is still in R.
#[derive(Clone, Debug)]
struct Face {
    leg: XLeg,
    rside: i64,
    key: [u8; 32],
    margin: i64,
    open: bool,
}

impl Face {
    /// What this side gains at the price `p` (below nothing a loss).
    fn gain(&self, p: i64) -> i64 {
        let d = worth(self.leg.size, p, self.leg.scale) - worth(self.leg.size, self.leg.entry, self.leg.scale);
        if self.rside == SIDE_B {
            d
        } else {
            -d
        }
    }
}

/// One reserve's book: R, the sides facing it, its claims (whose side each is), what each side was paid, and the coins
/// that came in and went out.
struct Book {
    r: Reserve,
    faces: Vec<Face>,
    claims: Vec<(usize, EitherNote)>,
    got: Vec<i64>,
    start: i64,
    came: i64,
    out: i64,
}

/// A leg of `n` units at `x` in market `m` (0 or 1), A long.
fn mleg(m: u8, n: i64, x: i64) -> XLeg {
    XLeg { market: [0x31 + m; 32], ..tpl().leg(n, x) }
}

impl Book {
    fn new(held: i64) -> Book {
        let r = reserve(2, held);
        Book { r, faces: vec![], claims: vec![], got: vec![], start: held, came: 0, out: 0 }
    }
    /// R takes the leg of a new side, bringing `added` coins (a hedge's floor); the side keeps `margin` in its position.
    fn take(&mut self, leg: XLeg, rside: i64, margin: i64, added: i64) -> Result<usize, String> {
        let row = self.r.row_for(&kpf_protocol::reserve::RowHead::of(&leg)).ok_or("no row")?;
        let next = take_adding(&self.r, rside, &leg, None, row, added).map_err(|e| e.to_string())?;
        self.came += added;
        self.r = next;
        self.faces.push(Face { leg, rside, key: [0x40 + self.faces.len() as u8; 32], margin, open: true });
        self.got.push(0);
        Ok(self.faces.len() - 1)
    }
    /// Side `i` closes at the price `p`: its true note applied.
    fn close(&mut self, i: usize, p: i64) -> Applied {
        let g = self.faces[i].gain(p);
        let value = BEHIND_LEAST + (-g).max(0).min(self.faces[i].margin);
        self.close_asking(i, g.max(0), value)
    }
    /// Side `i`'s note asking `asked` (a lie, or a close by both), holding `value`, applied.
    fn close_asking(&mut self, i: usize, asked: i64, value: i64) -> Applied {
        let f = self.faces[i].clone();
        assert!(f.open, "side {i} is open");
        let n = EitherNote { sid: self.r.sid, root: root_of(&f.leg), side: f.rside, payee: NONE, key: f.key, asked };
        let fl = floor_out(&self.r.t, f.rside, &f.leg, None).unwrap();
        let a = apply(&self.r, &n, &[f.leg], value).expect("the note applied");
        assert!(a.paid >= asked.min(fl), "the floor is paid at once, called or not: {} of {asked} (floor {fl})", a.paid);
        self.came += a.came;
        self.out += a.paid;
        self.got[i] += a.paid;
        if let Some((c, _)) = a.claim {
            self.claims.push((i, c));
        }
        self.faces[i].open = false;
        self.r = a.reserve;
        a
    }
    /// The level as a fraction (what is shared over the floors it is shared by), while called.
    fn level(&self) -> (i128, i128) {
        let r = &self.r;
        ((r.held - r.floors() + r.claims.paid1 - r.cr()) as i128, (r.eu() + r.floors()) as i128)
    }
    /// Every claim paid as due, in the order given (each again as long as it is paid something).
    fn pay(&mut self, order: &[usize]) {
        loop {
            let mut moved = false;
            for &k in order {
                if k >= self.claims.len() {
                    continue;
                }
                let (i, c) = self.claims[k];
                if c.asked == 0 {
                    continue;
                }
                let Ok(sp) = share_paid(&self.r, &c, NOTE_MIN) else { continue };
                let (e, capped, n) = claim_parts(&c.root);
                if !capped && n >= self.r.calls() {
                    assert!(c.side + sp.paid <= c.asked.min(self.r.level_of(e)), "no claim is paid beyond its ask or the level's part of its floor");
                }
                self.out += sp.paid;
                self.got[i] += sp.paid;
                self.r = sp.reserve;
                self.claims[k].1 = sp.again.unwrap_or(EitherNote { asked: 0, ..c });
                moved |= sp.paid > 0 || sp.again.is_none();
            }
            if !moved {
                break;
            }
        }
    }
    fn pay_all(&mut self) {
        let order: Vec<usize> = (0..self.claims.len()).collect();
        self.pay(&order);
    }
    /// Every claim paid as due, then each left (a part below a note's least that waits) ended by its key, which takes
    /// its part: what a claimant's loop does at the end of a call.
    fn finish(&mut self) {
        self.pay_all();
        for k in 0..self.claims.len() {
            let (i, c) = self.claims[k];
            if c.asked == 0 || c.payee != NONE {
                continue;
            }
            if let Ok(sp) = share_ended(&self.r, &c, NOTE_MIN) {
                self.out += sp.paid;
                self.got[i] += sp.paid;
                self.r = sp.reserve;
                self.claims[k].1 = EitherNote { asked: 0, ..c };
            }
        }
    }
    /// The invariant (4.1): R holds its floors; outside a call it holds them beyond what it owes; every coin counted.
    fn holds(&self) {
        let r = &self.r;
        assert!(r.held >= r.floors(), "R holds its floors: {} < {}", r.held, r.floors());
        if r.called == 0 {
            assert!(r.held - r.owed >= r.floors(), "outside a call R holds its floors beyond what it owes");
        }
        assert_eq!(r.held, self.start + self.came - self.out, "nothing is paid beyond what came in");
    }
}

/// `ir2_3`'s book (section 7.1): R holds 100 KAS; A long 10 at 10 in the position with 10 KAS, R short (A's floor 5).
fn ir2_3_book() -> (Book, usize) {
    let mut b = Book::new(100 * KAS);
    let a = b.take(mleg(0, 10 * SC, P10), SIDE_B, 10 * KAS, 0).unwrap();
    (b, a)
}

/// Ten sides each long 10 at 10 with 10 KAS, R short behind each, at its gate (section 7.2): R and the ten.
fn ten_sides(held: i64) -> Result<(Book, Vec<usize>), String> {
    let mut b = Book::new(held);
    let mut v = vec![];
    for _ in 0..10 {
        v.push(b.take(mleg(0, 10 * SC, P10), SIDE_B, 10 * KAS, 0)?);
    }
    Ok((b, v))
}

const P13: i64 = 1_300_000_000;
const P11: i64 = 1_100_000_000;

/// Section 7's rebuild D column, to the sompi (docs/DESIGN-RESERVE-SOUND.md, 11.1, `floors_tables`).
#[test]
fn floors_tables() {
    // P1: C long 10 at 20 behind R's order (C's floor 10), closed at 10; the market goes to 13. A 30, C 71.6.
    let (mut b, a) = ir2_3_book();
    let c = b.take(mleg(0, 10 * SC, 2 * P10), SIDE_A, 10 * KAS, 0).expect("a hedge passes the gate, and its floor fits");
    b.close(c, P10);
    assert_eq!(b.r.called, CALLED, "C's rest (90) is more than R's free coins (85.8): R is called");
    b.close(a, P13);
    b.finish();
    b.holds();
    assert_eq!((b.got[a], b.got[c]), (30 * KAS, 7_160_000_000), "P1: A 30, C 71.6");
    // P1 sized to fit: 10 at 19 (C's floor 9.5): R pays C 90 at once; A 11.6.
    let (mut b, a) = ir2_3_book();
    let c = b.take(mleg(0, 10 * SC, 1_900_000_000), SIDE_A, 10 * KAS, 0).unwrap();
    let ac = b.close(c, P10);
    assert_eq!((ac.paid, b.r.called), (90 * KAS, 0), "C's 90 paid at once");
    b.close(a, P13);
    b.finish();
    b.holds();
    assert_eq!((b.got[a], b.got[c]), (1_160_000_000, 90 * KAS), "P1 at 19: A 11.6, C 90");
    // P4: 1 unit at 1,900 (floor 95). A 5.08, C 96.52.
    let (mut b, a) = ir2_3_book();
    let c = b.take(mleg(0, SC, 1_900 * KAS), SIDE_A, 95 * KAS, 0).expect("a floor of 95 fits 100 less A's 5");
    assert!(take(&b.r, SIDE_A, &mleg(0, SC, 1_900 * KAS), 0).is_err(), "a second such leg is refused: no free coins for its floor");
    b.close(c, P10);
    b.close(a, P13);
    b.finish();
    b.holds();
    assert_eq!((b.got[a], b.got[c]), (508_000_000, 9_652_000_000), "P4: A 5.08 (its 0.08 below a note's least taken by its key), C 96.52");
    // P6: a market whose limit is 100 (ten times its index): the paper's 19 units at 100 (floor 95) is refused by the
    // rows' gate (140 KAS asked of R's 100); the most the gate lets through in one round is 14 units at 100 (floor 70),
    // and A has 6.77 (C 94.83). A second round would find R called.
    let (mut b, a) = ir2_3_book();
    assert!(b.take(mleg(0, 19 * SC, 100 * KAS), SIDE_A, 95 * KAS, 0).is_err(), "19 at 100: refused by the gate");
    assert!(b.take(mleg(0, 15 * SC, 100 * KAS), SIDE_A, 75 * KAS, 0).is_err(), "15 at 100: refused by the gate");
    let c = b.take(mleg(0, 14 * SC, 100 * KAS), SIDE_A, 70 * KAS, 0).expect("14 at 100");
    b.close(c, P10);
    b.close(a, P13);
    b.finish();
    b.holds();
    assert_eq!((b.got[a], b.got[c]), (677_333_334, 9_482_666_666), "P6 within the gate: A 6.77, C 94.83");
    // P5: an at-market leg closed by both: a close by both asks R nothing (rebuild D as amended, F1 of
    // docs/RESEARCH-RESERVE-EXPOSURE.md; at the engine `d_close_by_both_asks_no_reserve`): its note asks nothing, C's
    // leg and floor leave R, and A is paid 30.
    let (mut b, a) = ir2_3_book();
    let c = b.take(mleg(0, 10 * SC, P10), SIDE_A, 10 * KAS, 0).unwrap();
    b.close_asking(c, 0, NOTE_MIN);
    b.close(a, P13);
    b.finish();
    assert_eq!(b.got[a], 30 * KAS, "P5: A 30");
    // A liar L at the market asks 900, the lie stands: A 30, L 71.6.
    let (mut b, a) = ir2_3_book();
    let l = b.take(mleg(0, 10 * SC, P10), SIDE_A, 10 * KAS, 0).unwrap();
    b.close_asking(l, 900 * KAS, BEHIND_LEAST);
    b.close(a, P13);
    b.finish();
    b.holds();
    assert_eq!((b.got[a], b.got[l]), (30 * KAS, 7_160_000_000), "the liar: A 30, L 71.6");
    // The same with a colluder pair in a second market, floors 90 (45 each): A is due 0.08 beyond its floor while it is
    // open (a part below a note's least, which waits while a row has a unit); A 30, L 73.2
    // once it closes at no move.
    let (mut b, a) = ir2_3_book();
    let l = b.take(mleg(0, 10 * SC, P10), SIDE_A, 10 * KAS, 0).unwrap();
    let p1 = b.take(mleg(1, 90 * SC, P10), SIDE_A, 45 * KAS, 0).expect("the pair's long");
    let p2 = b.take(mleg(1, 90 * SC, P10), SIDE_B, 45 * KAS, 0).expect("the pair's short, a hedge");
    assert_eq!(b.r.floors(), 100 * KAS);
    b.close_asking(l, 900 * KAS, BEHIND_LEAST);
    b.close(a, P13);
    let (lv0, d0) = b.level();
    b.pay_all();
    let a_claim = b.claims.iter().find(|(i, _)| *i == a).unwrap().1;
    assert_eq!((b.got[a], b.r.level_of(claim_parts(&a_claim.root).0)), (5 * KAS, 8_000_000), "A is due 0.08 while the pair is open: below a note's least, it waits");
    b.close(p1, P10);
    let (lv1, d1) = b.level();
    assert!(lv1 * d0 >= lv0 * d1, "the level never falls");
    b.close(p2, P10);
    b.finish();
    b.holds();
    assert_eq!((b.got[a], b.got[l]), (30 * KAS, 7_320_000_000), "once the pair closes: A 30, L 73.2");
    // A stranger merges and nets A's two legs (long 10 at 10, short 10 at 13 at the market): the net's note asks what the
    // two entries locked, 30, and is senior: A 30 at once.
    let (mut b, a) = ir2_3_book();
    let a2 = b.take(mleg(0, 10 * SC, P13), SIDE_A, 10 * KAS, 0).unwrap();
    let legs = [b.faces[a].leg, b.faces[a2].leg];
    let n = EitherNote { sid: b.r.sid, root: chain_of(&legs), side: SIDE_B, payee: NONE, key: b.faces[a].key, asked: 30 * KAS };
    // (The two pieces leave as one note of two legs; R backs B in the first and A in the second: the net's note is of
    // one side, so it is written here of R's side in A's first leg, its second leg turned.)
    let turned = XLeg { dir: kpf_protocol::state::SHORT, ..legs[1] };
    let n = EitherNote { root: chain_of(&[legs[0], turned]), ..n };
    let ap = apply(&b.r, &n, &[legs[0], turned], BEHIND_LEAST).expect("the net's note");
    assert_eq!((ap.paid, ap.claim.is_none()), (30 * KAS, true), "the stranger's net: A paid 30 at once (senior)");
    // The thin pair at the market: 95 units each at 10 (floors 47.5 each). At a 10 % move A 10; at 30 %, A 14.28
    // (14.27619048) and C1 135.6 (135.62380952; C2 loses its 47.5).
    for (p, want_a, want_c1) in [(P11, 10 * KAS, None), (P13, 1_427_619_048, Some(13_562_380_952i64))] {
        let (mut b, a) = ir2_3_book();
        let c1 = b.take(mleg(0, 95 * SC, P10), SIDE_B, 4_750_000_000, 0).expect("C1 long, R short");
        let c2 = b.take(mleg(0, 95 * SC, P10), SIDE_A, 4_750_000_000, 0).expect("C2 short, R long: a hedge");
        b.close(c1, p);
        b.close(c2, p);
        b.close(a, p);
        b.finish();
        b.holds();
        assert_eq!(b.got[a], want_a, "the thin pair: A at {p}");
        if let Some(c) = want_c1 {
            assert_eq!(b.got[c1], c, "C1 at 13");
        }
    }

    // Ten sides, a 10 % move, R at its gate (86.3). No attack: called at the first note by the move rule; each 9.43.
    let gate = 8_630_000_000;
    let (mut b, v) = ten_sides(gate).unwrap();
    assert!(b.take(mleg(0, 10 * SC, P10), SIDE_B, 10 * KAS, 0).is_err(), "an eleventh leg: R is at its gate");
    let first = b.close(v[0], P11);
    assert_eq!((first.paid, b.r.called), (5 * KAS, CALLED), "the first note: its floor at once, R called by the move rule");
    for &i in &v[1..] {
        b.close(i, P11);
    }
    b.finish();
    b.holds();
    assert!(v.iter().all(|&i| b.got[i] == 943_000_000), "ten sides: 9.43 each, {:?}", b.got);
    // The owner first gives its free coins (36.3) through an off-market leg whose floor takes them (1 unit at 726): its
    // rest a claim beside the honest ones. Each honest side 5.51 (5.50984936).
    let (mut b, v) = ten_sides(gate).unwrap();
    let c = b.take(mleg(0, SC, 726 * KAS), SIDE_A, 3_630_000_000, 0).expect("the gift's floor takes the free coins");
    assert_eq!(b.r.held - b.r.floors(), 0, "nothing free left");
    b.close(c, P10);
    for &i in &v {
        b.close(i, P11);
    }
    b.finish();
    b.holds();
    assert!(v.iter().all(|&i| (550_984_936..=550_984_937).contains(&b.got[i])), "after the gift by a floor: 5.51 each (a sompi of rounding by the order of the parts), {:?}", b.got);
    // One facing side lies (asks 900) and the lie stands: each honest side 9.43, the liar its floor and one share.
    let (mut b, v) = ten_sides(gate).unwrap();
    b.close_asking(v[0], 900 * KAS, BEHIND_LEAST);
    for &i in &v[1..] {
        b.close(i, P11);
    }
    b.finish();
    assert!(v[1..].iter().all(|&i| b.got[i] == 943_000_000) && b.got[v[0]] == 943_000_000, "a liar beside nine: 9.43 each, the liar 9.43, {:?}", b.got);
    // A thin pair at the market is refused at the gate; with 31.33 KAS added for it (in a second market, floors 18.15
    // each; the gate asks 31.3269 of the pair's first leg), each honest side 10.
    let (mut b, v) = ten_sides(gate).unwrap();
    assert!(b.take(mleg(1, 363 * SC / 10, P10), SIDE_B, 1_815_000_000, 0).is_err(), "the pair's first leg asks the gate more");
    let q1 = b.take(mleg(1, 363 * SC / 10, P10), SIDE_B, 1_815_000_000, 3_133_000_000).expect("with 31.33 KAS added");
    let q2 = b.take(mleg(1, 363 * SC / 10, P10), SIDE_A, 1_815_000_000, 0).expect("the pair's second leg, a hedge");
    for &i in &v {
        b.close(i, P11);
    }
    // (The pair's market does not move: its legs close at no move, their floors released.)
    b.close(q1, P10);
    b.close(q2, P10);
    b.finish();
    assert!(v.iter().all(|&i| b.got[i] >= 10 * KAS - 1), "with coins added for the pair: 10 each, {:?}", b.got);

    // Section 4.4's table: a liar asks 900 beside 1, 5 or 9 honest claims (owed 10 each); the rest close at no move.
    for (k, liar, honest) in [(1usize, 8_430_000_000i64, 10 * KAS), (5, 4_430_000_000, 10 * KAS), (9, 943_000_000, 943_000_000)] {
        let (mut b, v) = ten_sides(gate).unwrap();
        b.close_asking(v[0], 900 * KAS, BEHIND_LEAST);
        for (j, &i) in v[1..].iter().enumerate() {
            b.close(i, if j < k { P11 } else { P10 });
        }
        b.finish();
        b.holds();
        assert_eq!(b.got[v[0]], liar, "{k} honest claims: the liar");
        assert!(v[1..=k].iter().all(|&i| b.got[i] == honest), "{k} honest claims: each honest side, {:?}", b.got);
    }

    // `ir2_4` at 15 %: 9.43 each (its floor 5 at once and 4.43 by the level).
    let (mut b, v) = ten_sides(gate).unwrap();
    for &i in &v {
        b.close(i, 1_150_000_000);
    }
    b.finish();
    assert!(v.iter().all(|&i| b.got[i] == 943_000_000), "ir2_4: 9.43 each, {:?}", b.got);

    // Capital (7.3; 11 KAS more in every reserve column: 1 KAS a position and R's own). One-sided: 97.3 to enter, 103
    // to pay every side in full by a call, 110.2 with no call.
    let paid_all = |held: i64| -> Option<(bool, bool)> {
        let (mut b, v) = ten_sides(held).ok()?;
        let mut called = false;
        for &i in &v {
            b.close(i, P11);
            called |= b.r.called != 0;
        }
        b.finish();
        Some((v.iter().all(|&i| b.got[i] == 10 * KAS), called))
    };
    let least = |ok: &dyn Fn(i64) -> bool| -> i64 {
        let (mut lo, mut hi) = (0i64, 1_000 * KAS);
        while hi - lo > KAS / 10 {
            let m = (lo + hi) / 2;
            if ok(m) {
                hi = m;
            } else {
                lo = m;
            }
        }
        hi
    };
    let enter = least(&|h| ten_sides(h).is_ok());
    let by_call = least(&|h| paid_all(h).is_some_and(|(all, _)| all));
    let no_call = least(&|h| paid_all(h).is_some_and(|(all, called)| all && !called));
    let round = |x: i64| (x + KAS / 20) / (KAS / 10);
    assert_eq!((round(enter + 11 * KAS), round(by_call + 11 * KAS), round(no_call + 11 * KAS)), (973, 1_030, 1_102), "one-sided: 97.3, 103, 110.2");
    // Set off within one market: five sides long and five short facing R (floors 50): 61 to enter and to pay every side
    // by a call (the book ends), 82 with no call.
    let set_off = |held: i64| -> Option<(bool, bool)> {
        let mut b = Book::new(held);
        let mut v = vec![];
        for k in 0..10 {
            v.push(b.take(mleg(0, 10 * SC, P10), if k % 2 == 0 { SIDE_B } else { SIDE_A }, 10 * KAS, 0).ok()?);
        }
        let mut called = false;
        let (longs, shorts): (Vec<usize>, Vec<usize>) = v.iter().partition(|&&i| b.faces[i].rside == SIDE_B);
        for i in longs {
            b.close(i, P11);
            called |= b.r.called != 0;
        }
        for i in shorts {
            b.close(i, P11);
        }
        b.finish();
        Some((v.iter().filter(|&&i| b.faces[i].rside == SIDE_B).all(|&i| b.got[i] == 10 * KAS), called))
    };
    let enter = least(&|h| set_off(h).is_some());
    let by_call = least(&|h| set_off(h).is_some_and(|(all, _)| all));
    let no_call = least(&|h| set_off(h).is_some_and(|(all, called)| all && !called));
    assert_eq!((round(enter + 11 * KAS), round(by_call + 11 * KAS), round(no_call + 11 * KAS)), (610, 610, 820), "set off: 61, 61, 82");
}

/// The level's one product in 64 bits (11.1, `level_arithmetic_in_64_bits`): floors of 1 sompi and of 10^17 sompi beside
/// 10^6 KAS free; the split share is the i128 share rounded down, or less by what the split's units round off.
#[test]
fn level_arithmetic_in_64_bits() {
    let free = 1_000_000 * KAS;
    let cases = [(free, 1, 1), (free, 1, 10i64.pow(17)), (free, 10i64.pow(17), 10i64.pow(17)), (free, 10i64.pow(17), 10i64.pow(17) + 1), (free, 5 * KAS, 50 * KAS), (free, 3_000_000_000, 3_000_000_001), (MARGIN_MAX, MARGIN_MAX / 2, MARGIN_MAX), (free, 1, 3_000_000_000_000_000_000), (7, 3, 9)];
    for (q, h, o) in cases {
        let s = level_share(q, h, o) as i128;
        let exact = q as i128 * h as i128 / o as i128;
        let u: i128 = [(3_000_000_000_000_000_000i128, 1_000_000_000_000i128), (3_000_000_000_000_000, 1_000_000_000), (3_000_000_000_000, 1_000_000), (3_000_000_000, 1_000)].iter().find(|(at, _)| o as i128 >= *at).map(|(_, u)| *u).unwrap_or(1);
        assert!(s <= exact, "never more than the exact share: {s} > {exact} ({q}, {h}, {o})");
        assert!(exact - s <= 2 * q as i128 * u / o as i128 + 1, "less by no more than the split's units: {s} against {exact} ({q}, {h}, {o})");
        if u == 1 {
            assert_eq!(s, exact, "exact below 3,000,000,000");
        }
    }
    // The call's pay with these numbers: a claim of floor 10^17 beside one of 1 sompi, 10^6 KAS free: no overflow.
    let mut r = reserve(2, free).with_level(10i64.pow(17) + 1, 0, 0);
    r.called = CALLED;
    r.owed = 2 * free;
    r.basis = r.owed;
    let big = claim_with(r.sid, 0, NONE, key(9), free, claim_root(10i64.pow(17), false, 0));
    let sp = share_paid(&r, &big, NOTE_MIN).expect("a part, no overflow");
    assert!(sp.paid <= level_share(free, 10i64.pow(17), 10i64.pow(17) + 1), "the part is the level's");
    let dust = claim_with(r.sid, 0, NONE, key(9), free, claim_root(1, false, 0));
    assert_eq!(level_share(free, 1, 10i64.pow(17) + 1), 0, "a floor of a sompi beside 10^17: its part rounds to nothing");
    assert!(share_paid(&r, &dust, NOTE_MIN).is_err(), "and waits while another claim is not counted whole");
}

/// 4,000 random books (11.1, `floors_random_books`): takes and hedges (some bringing coins), closes at random prices and
/// at the limit, lies, calls, parts paid in random orders, withdrawals and `back`. At every step R holds its floors (and,
/// outside a call, beyond what it owes); each side is paid at least `min(gain, floor)` at its note; under a call the
/// level never falls; no claim is paid beyond `min(ask, level x floor)`; nothing is paid beyond what came in.
#[test]
fn floors_random_books() {
    let mut g = Rng(0x5eed_f100_d000_0001);
    let mut calls_seen = 0;
    for _ in 0..4_000 {
        let mut b = Book::new(g.range(20, 400) * KAS);
        for _ in 0..g.range(1, 14) {
            let n = g.range(1, 30) * SC / 2;
            let x = g.range(1, 40) * P10 / 4;
            let added = if g.range(0, 3) == 0 { g.range(0, 20) * KAS } else { 0 };
            let _ = b.take(mleg(g.range(0, 1) as u8, n, x), if g.range(0, 1) == 0 { SIDE_A } else { SIDE_B }, g.range(1, 60) * KAS, added);
            b.holds();
            if g.range(0, 4) == 0 && b.r.called == 0 && b.r.owed == 0 {
                let amount = g.range(1, 50) * KAS;
                if let Ok(next) = withdrawn(&b.r, amount) {
                    assert!(next.held >= next.floors(), "a withdrawal keeps the floors");
                    b.out += amount;
                    b.r = next;
                }
            }
        }
        let mut open: Vec<usize> = (0..b.faces.len()).collect();
        while !open.is_empty() {
            let k = g.range(0, open.len() as i64 - 1) as usize;
            let i = open.remove(k);
            let before = (b.r.called, b.level(), b.r.calls());
            match g.range(0, 5) {
                0 => {
                    b.close_asking(i, g.range(0, 2_000) * KAS, BEHIND_LEAST);
                }
                1 => {
                    let p = b.faces[i].leg.price_max.min(g.range(1, 4) * 100 * P10);
                    b.close(i, p);
                }
                _ => {
                    b.close(i, g.range(1, 60) * P10 / 4);
                }
            }
            b.holds();
            let after = (b.r.called, b.level(), b.r.calls());
            if before.0 != 0 && after.0 != 0 && before.2 == after.2 && before.1 .1 > 0 && after.1 .1 > 0 {
                assert!(after.1 .0 * before.1 .1 >= before.1 .0 * after.1 .1, "the level never falls under a call");
            }
            if g.range(0, 2) == 0 {
                let mut order: Vec<usize> = (0..b.claims.len()).collect();
                for j in (1..order.len()).rev() {
                    order.swap(j, g.range(0, j as i64) as usize);
                }
                let before = b.level();
                b.pay(&order);
                let after = b.level();
                if b.r.called != 0 && before.1 > 0 && after.1 > 0 {
                    assert!(after.0 * before.1 >= before.0 * after.1, "paying parts never lowers the level");
                }
                b.holds();
            }
            if b.r.called != 0 {
                calls_seen += 1;
                if let Ok(next) = brought_back(&Reserve { called: 5_000, ..b.r }) {
                    // (Still called where a share was paid: it holds what its claims are still owed, decision A24C-F4.)
                    assert!(next.held >= next.owed - next.claims.paid1 - next.claims.paid2 + next.floors(), "back counts the floors");
                    assert_eq!(next.called != 0, next.claims.paid1 + next.claims.paid2 != 0);
                    b.r = next;
                    b.holds();
                }
            }
        }
        b.pay_all();
        b.holds();
    }
    assert!(calls_seen > 1_000, "the books are called often enough to test the call: {calls_seen}");
}
