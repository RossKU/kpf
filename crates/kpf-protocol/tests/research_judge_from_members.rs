//! Research (`docs/DESIGN-JUDGE-FROM-SEATS.md`; 2 December 2026; a model, no script): ONE deposit of a committee's
//! member as both the member's stake and judge stake (the founder: "I want them to be the same"). Four forms of the judge
//! are played against a lying quorum: (A) as built, a dedicated stake alone; (B) separate coins, members holding plain
//! judge stakes beside their members; (C) the caller's first form (the excess above the cap is skin AND judge stake, its
//! own committee barred both ways, kept age claimed); (D) the improved form (the excess above the cap is judge stake only,
//! stamped with its member, paid from the pool, its age kept under a judge lineage, never YES on its own committee).
//!
//! Standard library alone: `rustc --edition 2021 --test -O FILE -o OUT.exe`, then `OUT.exe --nocapture
//! --test-threads 1`. What a test asserts can fail; everything else is printed.
//!
//! Assumptions, each named where it is used:
//! - Fifteen members a committee; a price needs 6,700 bps of the total weight (`KpfEpochTable.attest`, 105-106); every
//!   weight capped at CAP = 2,000 KAS (decided, `DESIGN-COMMITTEE-STAKE.md` "Decided" 1), so a lie needs eleven members.
//! - The judge of `JudgeParams::testnet` (`judge.rs` 124-126): the trailing side takes the lead at 1.25 times the
//!   leader's total, a round of 12 h from each change of lead, stake aged 7 days before the charge, a tenth of the
//!   losers' stake burned, 100 KAS the least stake; a charge contested within an hour with a bond of 10 KAS
//!   (`committee.rs` 228-231). A dispute is OPENED by one stake (`judge.rs` 475-499) and only the trailing side adds
//!   (531): the opener's size matters. A verdict takes min(stake, NO) and pays the charge's author a tenth of it
//!   (`KpfCommittee.sil` 300-333); a refuted charge does not empty the member (decided 3).
//! - The game played on each charge (`verdict`): the honest side opens with one stake; the liar answers with all it
//!   has if that takes the lead (its best: the honest side must then bring 1.25 times it); the honest side answers
//!   with all it has if that retakes. Nobody else joins. Liars charge themselves and settle first, so a slash's
//!   author share is theirs (review S2), unless capped at the bond (D6).
//! - The take of a 13-h lie: the reserve of `research_whole.rs` (forty users of 1,000 KAS, a reserve of 2,132 under a
//!   gross of 40,000) under the payout limit as decided (5 % at once, 2 % an hour): `research_committee_stake.rs`'s
//!   arithmetic, copied, 1.42 % of the gross under honest owners and 6.92 % where the owner is the accomplice.
//! - ASSUMED, measured by nobody: 2,000 operations a day at 0.002 KAS of oracle fees (0.24 KAS a member a day, review S4); a
//!   member's running cost 1 KAS a day; every honest member pledges P = one cap unless said; 5,000 KAS of dedicated honest
//!   judge stake (J0) unless said; a custodian plans a lie seven days ahead (its stake is moved and aged).

#![allow(dead_code)]

const N: usize = 15;
const LIARS: usize = 11;
const CAP: i64 = 2_000;
const QUORUM_BPS: i64 = 6_700;
const BPS: i64 = 10_000;
/// `JudgeParams::testnet` and `ChargeParams::testnet`.
const MU_BPS: i64 = 12_500;
const ROUND_H: f64 = 12.0;
const CONTEST_H: f64 = 1.0;
const BURN: f64 = 0.10;
const MIN_STAKE: i64 = 100;
const BOND: i64 = 10;
/// The author's share of a slash (`KpfCommittee.rewardOf`, `REWARD_DIV`).
const REWARD: f64 = 0.10;
/// The decided payout limit; epochs of an hour; the earliest verdict.
const BURST: f64 = 0.05;
const REFILL_H: f64 = 0.02;
const EPOCHS_H: usize = 12;
const VERDICT_H: usize = 13;
/// The book of `research_whole.rs`.
const RESERVE: f64 = 2_132.0;
const USERS: usize = 40;
const MARGIN: f64 = 55.0;
const GROSS: f64 = 40_000.0;
/// Assumed (header).
const OPS_DAY: f64 = 2_000.0;
const ORACLE_FEE: f64 = 0.002;
const MEMBER_RUN_KAS_DAY: f64 = 1.0;
const J0: i64 = 5_000;

fn quorum_of(total: i64) -> i64 {
    ((total as i128 * QUORUM_BPS as i128 + BPS as i128 - 1) / BPS as i128) as i64
}

/// `JudgeParams::need`: what takes the lead from a leader of `l`.
fn need(l: i64) -> i64 {
    (l * MU_BPS + BPS - 1) / BPS
}

struct Rng(u64);
impl Rng {
    fn new(seed: u64) -> Rng {
        Rng(seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407) | 1)
    }
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn f(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
}

// ================= The take of a lie (copied from research_committee_stake.rs) =================

fn lie_of_epochs(epochs: usize, burst: f64, refill_h: f64) -> f64 {
    let (mut held, mut level) = (1.0f64, burst);
    for e in 0..epochs {
        if e > 0 {
            level = (level + refill_h / EPOCHS_H as f64 * held).min(burst * held);
        }
        let pay = level.min(held);
        level -= pay;
        held -= pay;
    }
    1.0 - held
}

fn lie_of_hours(hours: usize, burst: f64, refill_h: f64) -> f64 {
    lie_of_epochs(hours * EPOCHS_H, burst, refill_h)
}

fn lie_with_steps(h0: f64, when: &[usize], hours: usize) -> f64 {
    let (mut held, mut level, mut out) = (h0, BURST * h0, 0.0);
    for e in 0..hours * EPOCHS_H {
        if e > 0 {
            level = (level + REFILL_H / EPOCHS_H as f64 * held).min(BURST * held);
        }
        for w in when {
            if *w == e {
                held += MARGIN;
                level = (level + MARGIN).min(BURST * held);
            }
        }
        let pay = level.min(held);
        level -= pay;
        held -= pay;
        out += pay;
    }
    out
}

fn custodian_take(hours: usize) -> f64 {
    let mut g = Rng::new(5);
    let mut worst = 0.0f64;
    for _ in 0..500 {
        let when: Vec<usize> = (0..USERS).map(|_| (g.f() * (VERDICT_H * EPOCHS_H) as f64) as usize).collect();
        worst = worst.max(lie_with_steps(RESERVE, &when, hours));
    }
    worst
}

/// What a 13-h lie takes, per KAS of gross: (honest owners, owners the accomplice).
fn take_rates() -> (f64, f64) {
    (lie_of_hours(VERDICT_H, BURST, REFILL_H) * RESERVE / GROSS, custodian_take(VERDICT_H) / GROSS)
}

/// The allotted base of review S2 (33 reserves allotted for 14 h under fifteen members of 2,000): what the liars took.
fn allotted_take() -> f64 {
    let qw = quorum_of(30_000) as f64;
    let a14 = RESERVE * lie_of_hours(14, BURST, REFILL_H);
    (qw / a14).floor() * RESERVE * lie_of_epochs(VERDICT_H * EPOCHS_H + 1, BURST, REFILL_H)
}

// ================= One dispute =================

#[derive(Clone, Copy, Debug)]
struct Out {
    /// A verdict was had (somebody contested).
    contested: bool,
    no_wins: bool,
    changes: u32,
    /// What each side had at risk when the last round closed.
    no: i64,
    yes: i64,
}

/// One charge's dispute as played here (header): the honest side opens with `open` (one stake; up to seven with C9)
/// and holds `h` in all; the liar holds `l`.
fn verdict(h: i64, open: i64, l: i64) -> Out {
    let open = open.min(h);
    if open < MIN_STAKE {
        return Out { contested: false, no_wins: false, changes: 0, no: 0, yes: 0 };
    }
    if l < need(open) {
        return Out { contested: true, no_wins: true, changes: 0, no: open, yes: 0 };
    }
    if h >= need(l) {
        Out { contested: true, no_wins: true, changes: 2, no: h, yes: l }
    } else {
        Out { contested: true, no_wins: false, changes: 1, no: open, yes: l }
    }
}

/// The hours a dispute keeps what is committed to it: the contest's hour and a round for each lead.
fn hours_of(changes: u32) -> f64 {
    CONTEST_H + ROUND_H * (changes as f64 + 1.0)
}

/// A stall: the liar answers at the least each time; the honest side answers with `f` times the liar's total (at least
/// what takes the lead), up to `h`. The changes of lead, the most honest stake held at once, what the liar loses and
/// whether NO won.
fn stall(h: i64, open: i64, l: i64, f_bps: i64) -> (u32, i64, i64, bool) {
    let (mut no, mut yes, mut changes) = (open.min(h), 0i64, 0u32);
    loop {
        let n = need(no);
        if l < n {
            return (changes, no, yes, true);
        }
        yes = n;
        changes += 1;
        let want = need(yes).max((yes as i128 * f_bps as i128 / BPS as i128) as i64);
        if want > h {
            if need(yes) <= h {
                no = h;
                changes += 1;
                continue;
            }
            return (changes, no, yes, false);
        }
        no = want;
        changes += 1;
    }
}

// ================= A lie on one committee =================

#[derive(Clone, Copy, Debug, Default)]
struct Lie {
    net: f64,
    slashed: f64,
    yes_lost: f64,
    honest_won: f64,
    honest_lost: f64,
    honest_committed: f64,
    true_verdicts: usize,
    hours: f64,
}

/// A lie by `seats` members, each with `skin` at home, taking `take`: each member charged once; each charge contested
/// with `h_total / seats`, opened by one stake of `open`; defended with `l_total / seats`. The liars settle their own
/// charges first, so the author's share is theirs: a tenth as built, at most the bond under D6.
fn lie(take: f64, members: usize, skin: i64, h_total: i64, open: i64, l_total: i64, d6: bool) -> Lie {
    let mut r = Lie::default();
    let h = h_total / members as i64;
    let l = l_total / members as i64;
    for _ in 0..members {
        let o = verdict(h, open, l);
        if !o.contested {
            continue;
        }
        r.honest_committed += o.no as f64;
        r.hours = r.hours.max(hours_of(o.changes));
        if o.no_wins {
            let s = skin.min(o.no) as f64;
            let tenth = REWARD * s;
            let reward = if d6 { tenth.min(BOND as f64) } else { tenth };
            r.slashed += s;
            r.net += reward - s - o.yes as f64;
            r.yes_lost += o.yes as f64;
            r.honest_won += (1.0 - BURN) * o.yes as f64;
            r.true_verdicts += 1;
        } else {
            r.honest_lost += o.no as f64;
            r.net += (1.0 - BURN) * o.no as f64;
        }
    }
    r.net += take;
    r
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Form {
    /// (A) as built: a dedicated stake alone.
    Built,
    /// (B) separate coins: members hold plain judge stakes of P beside their members; no bar; age begins again.
    Separate,
    /// (C) the caller's first form: the excess P is skin and judge stake; its own committee barred both ways.
    First,
    /// (D) the improved form: P is judge stake only; NO on its own committee allowed, YES never; age kept.
    Improved,
}

impl Form {
    fn name(&self) -> &'static str {
        match self {
            Form::Built => "(A) built: dedicated stake alone",
            Form::Separate => "(B) separate coins",
            Form::First => "(C) the first form",
            Form::Improved => "(D) the improved form",
        }
    }
    fn paid(&self) -> bool {
        matches!(self, Form::First | Form::Improved)
    }
    fn kept_age(&self) -> bool {
        matches!(self, Form::Improved)
    }
}

/// A lie by eleven insiders of committee A among `k` committees, every other member honest. Every member holds a cap at home and
/// pledges `p` (forms B to D; in B as plain stake beside). The liars defend with their own capital `p` a member (in C
/// and D unplanned it is barred from A's charges; planned it was moved to plain stake seven days before) and `extra`.
/// Returns (honest eligible, opener, liars eligible, a liar's skin).
fn pools(form: Form, k: usize, p: i64, j0: i64, extra: i64, planned: bool) -> (i64, i64, i64, i64) {
    let honest_a = (N - LIARS) as i64 * p;
    let honest_others = (N * (k - 1)) as i64 * p;
    let liars_own = LIARS as i64 * p;
    match form {
        // Nobody pays a member to hold judge stake; the liars hold their capital as dedicated stake if they plan.
        Form::Built => (j0, CAP.min(j0.max(0)), extra + if planned { liars_own } else { 0 }, CAP),
        Form::Separate => (j0 + honest_a + honest_others, p.max(CAP.min(j0)), extra + liars_own, CAP),
        Form::First => {
            let l = extra + if planned { liars_own } else { 0 };
            let skin = if planned { CAP } else { CAP + p };
            (j0 + honest_others, p.max(CAP.min(j0)), l, skin)
        }
        Form::Improved => {
            let l = extra + if planned { liars_own } else { 0 };
            (j0 + honest_a + honest_others, p.max(CAP.min(j0)), l, CAP)
        }
    }
}

// ================= Tests =================

#[test]
fn the_game_of_one_dispute() {
    // Who wins, by the honest share of the stake brought, with an opener of all and an opener of one small stake.
    let l = 10_000;
    let least = |open_all: bool| -> f64 {
        let mut h = 1;
        loop {
            let open = if open_all { h } else { MIN_STAKE.min(h) };
            if verdict(h, open, l).no_wins {
                return h as f64 / (h + l) as f64;
            }
            h += 1;
        }
    };
    let (all, small) = (least(true), least(false));
    println!("the least honest share of the stake brought that keeps a verdict true: opening with all it has {:.2} %; opening with one small stake, the liar answering with all it has {:.2} %", 100.0 * all, 100.0 * small);
    assert!((all - 4.0 / 9.0).abs() < 0.001, "{all}");
    assert!((small - 5.0 / 9.0).abs() < 0.001, "{small}");

    // The time stake is held: undefended, defended, and a stall at each honest answering factor.
    println!("hours a charge holds what is committed: undefended {:.0}; defended and answered with all {:.0}", hours_of(0), hours_of(2));
    println!("a stall (the liar answers at the least; the honest side holds 40,000 and answers with f times the liar's total), the liar holding L:");
    println!("  f | L | changes | hours | most honest stake held | the liar's YES lost | NO won");
    for l in [10_000i64, 30_000] {
        for f in [12_500i64, 15_625, 20_000, 30_000, 1_000_000] {
            let (c, held, yes, won) = stall(40_000, CAP, l, f);
            let fname = if f >= 1_000_000 { "all".to_string() } else { format!("{:.2}", f as f64 / BPS as f64) };
            println!("  {fname} | {l} | {c} | {:.0} | {held} | {} | {won}", hours_of(c), if won { yes } else { 0 });
        }
    }
    // Answering with everything ends a stall the liar cannot win in two changes; at the least it takes many.
    let (c_all, _, _, w_all) = stall(40_000, CAP, 30_000, 1_000_000);
    let (c_min, _, _, w_min) = stall(40_000, CAP, 30_000, 12_500);
    assert!(w_all && w_min && c_all <= 2 && c_min > 6, "{c_all} {c_min}");
    // A decoy: a lie stalled to hold the honest pool. What holding all of it for 37 h costs the decoy.
    println!("a decoy that holds an honest pool answering with all for {:.0} h loses one answer: 1.25 times the opener, {} KAS", hours_of(2), need(CAP));
}

#[test]
fn one_coin_two_risks() {
    let (fh, fa) = take_rates();
    println!("a 13-h lie takes {:.2} % of the gross under honest owners, {:.2} % where the owner is the accomplice", 100.0 * fh, 100.0 * fa);
    assert!(fh > 0.0141 && fh < 0.0143 && fa > 0.068 && fa < 0.070, "{fh} {fa}");
    let g = 1_000_000.0;
    let take = fh * g;
    println!("the base: eleven liars of committee A at a cap of {CAP}, every member pledging P = {CAP}, J0 = {J0} of dedicated honest stake, a gross of {g:.0} under A (honest owners): the lie takes {take:.0}");
    for k in [1usize, 3] {
        println!("  {k} committee(s): form | honest eligible | liars eligible | skin a liar | paid | the liars' net, undefended | defended with their own P a member (planned) | verdicts true of 11 | hours held");
        for form in [Form::Built, Form::Separate, Form::First, Form::Improved] {
            let (h, open, l0, skin) = pools(form, k, CAP, J0, 0, false);
            let un = lie(take, LIARS, skin, h, open, l0, form == Form::Improved);
            let (h2, open2, l2, skin2) = pools(form, k, CAP, J0, 0, true);
            let de = lie(take, LIARS, skin2, h2, open2, l2, form == Form::Improved);
            println!("    {} | {h} | {l2} | {skin} | {} | {:.0} | {:.0} | {} | {:.0}", form.name(), form.paid(), un.net, de.net, de.true_verdicts, de.hours);
        }
    }
    // Two risks on one coin: a coalition of eleven members on A and eleven on B lies on both at once (first form). Each
    // liar holds a cap at home and P of excess on its member; A's excess defends B's lie and B's defends A's (the bar
    // is on its own committee). What is SHOWN as standing behind the two committees, and what the coalition can lose.
    let p = CAP;
    let shown_skin = 2.0 * LIARS as f64 * (CAP + p) as f64;
    let shown_judge = 2.0 * LIARS as f64 * p as f64;
    let at_risk = 2.0 * LIARS as f64 * (CAP + p) as f64;
    println!("two lies at once by one coalition, first form: shown behind A and B {:.0} of skin and {:.0} of its judge stake ({:.0} in all); what the coalition can lose {:.0}",
        shown_skin, shown_judge, shown_skin + shown_judge, at_risk);
    // The improved form: the excess is not skin, so nothing is shown twice (an identity: printed, not asserted).
    let shown_d = 2.0 * LIARS as f64 * CAP as f64 + 2.0 * LIARS as f64 * p as f64;
    println!("  improved form: shown {:.0} = what can be lost {:.0}", shown_d, at_risk);
    // The first form's C4 enforced on return: a liar's excess, out in a dispute it set up against its own straw man,
    // escapes the member's fate for the burn.
    let escape = BURN * p as f64;
    println!("first form, C4 on return: a liar's excess of {p} escapes its member's slash by losing a bet to its own straw man: it loses the burn, {escape:.0} KAS");
    // C4 read as review S9 (a member with a hold commits nothing): a charge that nobody contests holds for an hour and
    // costs its bond, so the honest judge of k committees is frozen for a lie's 13 h at 10 KAS a member an hour.
    for k in [3usize, 10] {
        let honest_members = (N - LIARS) + N * (k - 1);
        println!("first form, a held member commits nothing (S9): freezing the {honest_members} honest members of {k} committees for 13 h costs {} KAS of bonds", honest_members as i64 * BOND * 13);
    }

    // What must stand ready for one lie: an opener of a cap on each of eleven charges (a verdict takes no more than NO),
    // and against a defence of y a charge, 1.25 y in all on it.
    for y in [0i64, CAP, 2 * CAP] {
        let need_all = LIARS as i64 * if y < need(CAP) { CAP } else { need(y) };
        println!("the honest stake that must stand ready for one lie defended with {y} a charge: {need_all}");
    }
    // A second lie in the week, and two at once, against an honest pool sized for one lie: 30,000 (the liars defend
    // with 2,000 a charge, so 27,500 wins all eleven). The second lie is eleven new members (the first eleven were
    // slashed whole), each with a cap and 2,000 of YES.
    let pool = 30_000i64;
    let l = LIARS as i64 * CAP;
    println!("a second lie in the week against an honest pool of {pool} (the liars defend with {l}):");
    for form in [Form::Separate, Form::Improved] {
        let first = lie(take, LIARS, CAP, pool, CAP, l, form == Form::Improved);
        let h2 = if form.kept_age() { pool } else { (pool as f64 - first.honest_committed).max(0.0) as i64 };
        let second = lie(take, LIARS, CAP, h2, CAP, l, form == Form::Improved);
        println!("  {}: the first lie commits {:.0}, verdicts true {} of 11, the liars net {:.0}; the second meets {h2}: verdicts true {}, the liars net {:.0}",
            form.name(), first.honest_committed, first.true_verdicts, first.net, second.true_verdicts, second.net);
        if form == Form::Separate {
            assert!(second.net > 0.0 && second.true_verdicts == 0, "age begun again: the second lie is unopposed");
        } else {
            assert!(second.net < 0.0 && second.true_verdicts == LIARS, "age kept: the second lie meets the same pool");
        }
    }
    let both = lie(take, LIARS, CAP, pool / 2, CAP, l, true);
    println!("two lies at once against the same {pool}, split: each meets {}: verdicts true {} of 11, each nets the liars {:.0} (every form alike: one coin answers one verdict)", pool / 2, both.true_verdicts, both.net);
}

#[test]
fn the_conditions() {
    // (a) A cap on what one member commits to one side of one charge. One committee: four honest witnesses, each with 3 caps
    // pledged; the liars defend with plain stake L. The least L that turns the verdicts.
    let turns = |per_member: i64| -> i64 {
        let h = 4 * per_member + J0;
        let mut l = 0;
        while lie(0.0, LIARS, CAP, h, CAP, l, true).true_verdicts == LIARS {
            l += 100;
        }
        l
    };
    let (uncapped, capped) = (turns(3 * CAP), turns(CAP));
    println!("(a) four honest witnesses with 3 caps each and J0: the liars' plain stake that turns the verdicts: {uncapped} uncapped, {capped} with a commit cap of one cap a member");
    assert!(capped < uncapped, "a per-seat cap does not weaken the honest side");

    // (b) Its own committee. One committee, eleven liars: forbidden outright (the first form) against NO allowed (improved).
    let (hc, oc, lc, sc) = pools(Form::First, 1, CAP, J0, 0, true);
    let (hd, od, ld, sd) = pools(Form::Improved, 1, CAP, J0, 0, true);
    assert!(hd > hc);
    let take = 0.0142 * 1_000_000.0;
    println!("(b) one committee: forbidden outright: honest {hc}, liars' net {:.0}; NO allowed to its own members: honest {hd}, liars' net {:.0}", lie(take, LIARS, sc, hc, oc, lc, true).net, lie(take, LIARS, sd, hd, od, ld, true).net);
    // A coalition of thirteen members, eleven signing and two clean, each clean member with five caps pledged; two honest
    // members with one cap. If members that did not sign may judge either side, the clean members defend the lie.
    let clean_yes = 2 * 5 * CAP;
    let honest = 2 * CAP + J0;
    let caller_b = lie(take, LIARS, CAP, honest, CAP, clean_yes, true);
    let improved_b = lie(take, LIARS, CAP, honest, CAP, 0, true);
    println!("    two clean members of the coalition with {clean_yes} pledged: if non-signers may judge either side, verdicts true {} of 11 (liars net {:.0}); with YES barred to its own committee, {} of 11 ({:.0})",
        caller_b.true_verdicts, caller_b.net, improved_b.true_verdicts, improved_b.net);

    // (c) Kept age, recycled through a straw man: the attacker's aged stake X wins against its own straw man S; the
    // principal comes back with its age, the winnings are paid out as coins (D2). With the winnings put into the stake
    // instead, aged stake would be minted.
    let (x, s) = (10_000.0f64, 2_000.0f64);
    let aged_before = x;
    let won = (1.0 - BURN) * s;
    let aged_after = x;
    let aged_minted = x + won;
    println!("(c) a straw-man cycle: aged stake {aged_before:.0} before, {aged_after:.0} after (winnings {won:.0} paid out as coins, {:.0} burned); were the winnings kept in the stake, {aged_minted:.0} aged", BURN * s);

    // (d) The self-charge (S2): the honest NO, as a share of the liars' 22,000, at which the lie stops paying on the
    // allotted base of S2 (the liars took the allotted take).
    let taken = allotted_take();
    let skin = (LIARS as i64 * CAP) as f64;
    let j_built = taken / ((1.0 - REWARD) * skin);
    let j_d6 = (taken + LIARS as f64 * BOND as f64) / skin;
    println!("(d) the allotted base: the liars took {taken:.0}; the honest NO needed: {:.1} % with the author's tenth theirs (S2); {:.1} % with the share capped at the bond (D6); at all of it they net {:.0} and {:.0}",
        100.0 * j_built, 100.0 * j_d6, taken - (1.0 - REWARD) * skin, taken - skin + LIARS as f64 * BOND as f64);
    assert!((taken - 18_831.0).abs() < 2.0, "{taken}");
    assert!(j_built > 0.950 && j_built < 0.952 && j_d6 > 0.860 && j_d6 < 0.862, "{j_built} {j_d6}");
    // A self-charge under D6 loses: the liar opens its own charge with the least stake, which the verdict takes.
    println!("    a self-charge under D6: the member loses {MIN_STAKE}, its author gets {} back: {} a charge", BOND.min(MIN_STAKE / 10), BOND.min(MIN_STAKE / 10) - MIN_STAKE);

    // (e) is the stall of the first test.
    // (f) A member that judges wrongly: losing the bet only, or the weight too. Under a bought judge every honest
    // witness that opposed the lie loses its bet; with weight lost too, its member is emptied and the coalition fills it.
    let honest_members = (N - LIARS) as i64;
    println!("(f) a bought judge acquits a lie of committee A: each of A's {honest_members} honest witnesses loses its committed NO; with its weight lost too, A's quorum becomes 15 of 15 for {} KAS of new members", honest_members * CAP);

    // (g) What a correct NO earns.
    println!("(g) a correct NO, undefended: its stake back, and the author's share of a slash of {CAP}: {:.0} as built, {} under D6; defended with YES y: 0.9 y pro rata", REWARD * CAP as f64, BOND);
}

#[test]
fn income_for_excess() {
    let oracle_fee_member_day = OPS_DAY * ORACLE_FEE * 0.95 * 0.95 / N as f64;
    println!("oracle fees of {OPS_DAY} operations a day: {oracle_fee_member_day:.3} KAS a member a day, {:.1} a year", 365.0 * oracle_fee_member_day);
    assert!((oracle_fee_member_day - 0.24).abs() < 0.005);
    // Pay by weight only (decided): what a member earns on its deposit.
    for d in [CAP, 2 * CAP, 3 * CAP, 10 * CAP] {
        println!("  by weight only: a deposit of {d} earns {:.2} % a year", 100.0 * 365.0 * oracle_fee_member_day / d as f64);
    }
    // The share s of the pool, paid by aged pledge up to m caps a member, every member pledging m caps: what makes the
    // pledge earn r a year on the testnet's flow; and the flow that pays a member its cap and its pledge at r and its
    // running cost.
    println!("  m | r | share of the pool needed on the testnet's flow | the flow that pays all (operations a day) | the pledge's share of that pool | oracle fees an operation at 2,000 a day");
    for m in [0.5f64, 1.0, 2.0] {
        for r in [0.05f64, 0.10] {
            let pledge = m * CAP as f64;
            let s_needed = pledge * r / (365.0 * oracle_fee_member_day);
            let member_day = (CAP as f64 + pledge) * r / 365.0 + MEMBER_RUN_KAS_DAY;
            let pool_day = N as f64 * member_day;
            let ops = pool_day / (ORACLE_FEE * 0.95 * 0.95);
            let share = (pledge * r / 365.0) / member_day;
            println!("  {m} | {:.0} % | {:.0} % | {ops:.0} | {:.1} % | {:.4}", 100.0 * r, 100.0 * s_needed, 100.0 * share, pool_day / (OPS_DAY * 0.95 * 0.95));
            if m == 1.0 && r == 0.05 {
                assert!(s_needed > 1.0, "the testnet's flow pays one cap of pledge at 5 %");
            }
        }
    }
    // A member's income by deposit under the improved form, at the flow that pays m = 1 at 5 % (the share s of that row):
    // the pool split (1 - s) by weight and s by aged pledge up to one cap, every other member pledging one cap.
    let s = 0.177;
    let pool_member_day = N as f64 * ((CAP as f64 * 2.0) * 0.05 / 365.0 + MEMBER_RUN_KAS_DAY) / N as f64;
    for d in [CAP, 2 * CAP, 3 * CAP, 10 * CAP] {
        let pledge = ((d - CAP).min(CAP)) as f64;
        let inc = 365.0 * pool_member_day * ((1.0 - s) + s * pledge / CAP as f64);
        println!("  improved, at that flow: a deposit of {d} (pledging {pledge:.0}) earns {inc:.0} KAS a year, {:.1} % on its deposit before its running cost", 100.0 * inc / d as f64);
    }
    // Idle whales: one member pledging 100 caps, fourteen pledging one, the judge share paid by aged pledge with and
    // without a cap of m caps a member.
    let whale = 100.0 * CAP as f64;
    let rest = 14.0 * CAP as f64;
    println!("  one member pledging 100 caps, fourteen one cap: the whale takes {:.0} % of the judge share uncapped, {:.1} % at m = 1", 100.0 * whale / (whale + rest), 100.0 / 15.0);
}

/// The custodian of part 4: it holds the share q >= 11/15 of every committee's members and the share e of all pledged
/// excess E (k committees of fifteen members pledging P each). (honest eligible, custodian eligible) on a lie of committee A.
fn custodian_pools(form: Form, k: usize, e: f64, j0: f64, planned: bool) -> (f64, f64) {
    let total = (N * k) as f64 * CAP as f64;
    let kf = k as f64;
    match form {
        // Nobody pays the members to hold judge stake: the honest side is the dedicated stake; the custodian brings
        // its capital as dedicated stake.
        Form::Built => (j0, e * total),
        Form::Separate => ((1.0 - e) * total + j0, e * total),
        Form::First => {
            let h = (1.0 - e) * total * (kf - 1.0) / kf + j0;
            let c = e * total * if planned { 1.0 } else { (kf - 1.0) / kf };
            (h, c)
        }
        Form::Improved => ((1.0 - e) * total + j0, e * total * if planned { 1.0 } else { (kf - 1.0) / kf }),
    }
}

/// The least custodian share e of all pledged excess at which its lie is upheld on every charge.
fn least_e(form: Form, k: usize, j0: f64, planned: bool, open_all: bool) -> Option<f64> {
    (0..=1000).map(|i| i as f64 / 1000.0).find(|e| {
        let (h, c) = custodian_pools(form, k, *e, j0, planned);
        let (h1, c1) = ((h / LIARS as f64) as i64, (c / LIARS as f64) as i64);
        let open = if open_all { h1 } else { CAP.min(h1) };
        h1 >= 0 && !verdict(h1, open, c1).no_wins && verdict(h1, open, c1).contested || (h1 < MIN_STAKE && c1 >= 0)
    })
}

#[test]
fn custodians_on_k_committees() {
    println!("a custodian with eleven members of fifteen on every committee and the share e of all pledged excess lies on one; P = {CAP} a member; the least e at which its lie is upheld (opener one pledge | opener of seven pledges, C9):");
    for j0 in [0.0f64, 20_000.0] {
        println!("  J0 = {j0:.0}:");
        for k in [1usize, 3, 10] {
            let mut line = Vec::new();
            for (form, planned) in [(Form::Built, true), (Form::Separate, true), (Form::First, false), (Form::First, true), (Form::Improved, false), (Form::Improved, true)] {
                let a = least_e(form, k, j0, planned, false);
                let b7 = {
                    // seven pledges open (C9)
                    (0..=1000).map(|i| i as f64 / 1000.0).find(|e| {
                        let (h, c) = custodian_pools(form, k, *e, j0, planned);
                        let (h1, c1) = ((h / LIARS as f64) as i64, (c / LIARS as f64) as i64);
                        let o = verdict(h1, (7 * CAP).min(h1), c1);
                        !o.contested || !o.no_wins
                    })
                };
                let f = |x: Option<f64>| x.map_or("never".to_string(), |v| format!("{v:.3}"));
                line.push(format!("{}{} {} | {}", form.name(), if planned { " planned" } else { " unplanned" }, f(a), f(b7)));
            }
            println!("    k = {k}: {}", line.join("; "));
        }
    }
    // The improved form's bar buys nothing against a custodian that plans: its threshold is that of separate coins.
    for k in [3usize, 10] {
        let b = least_e(Form::Separate, k, 0.0, true, false).unwrap();
        let d = least_e(Form::Improved, k, 0.0, true, false).unwrap();
        let du = least_e(Form::Improved, k, 0.0, false, false).unwrap();
        assert!((b - d).abs() < 0.002, "{b} {d}");
        assert!(du >= d, "{du} {d}");
    }
    // With the custodian holding 11/15 of every committee's pledges (its members' own), what a lie costs it when it plans.
    let (fh, _) = take_rates();
    for k in [1usize, 3, 10] {
        let e = 11.0 / 15.0;
        let (h, c) = custodian_pools(Form::Improved, k, e, J0 as f64, true);
        let l = lie(fh * 1_000_000.0, LIARS, CAP, h as i64, CAP, c as i64, true);
        println!("  k = {k}, e = 11/15, planned, J0 = {J0}: honest {h:.0} against {c:.0}: verdicts true {} of 11; the custodian nets {:.0} on a gross of 1,000,000 (it wins {:.0} of honest NO)", l.true_verdicts, l.net, l.honest_lost * 0.9);
    }
    // What it loses where the verdicts hold: just below its threshold.
    let k = 10;
    let e_star = least_e(Form::Improved, k, 0.0, true, false).unwrap();
    let e = e_star - 0.01;
    let (h, c) = custodian_pools(Form::Improved, k, e, 0.0, true);
    let l = lie(0.0, LIARS, CAP, h as i64, CAP, c as i64, true);
    println!("  k = 10, e = {e:.3}, just below its threshold: the custodian loses {:.0} of skin and {:.0} of YES", l.slashed, l.yes_lost);
}

/// The least stake of any set of members whose capped weight reaches the quorum, by the stake `skin` each holds.
fn cheapest_quorum(w: &[i64], skin: &[i64]) -> (i64, usize) {
    let q = quorum_of(w.iter().sum());
    let mut best = (i64::MAX, 0usize);
    for m in 1u32..(1u32 << N) {
        let (mut ws, mut ss) = (0i64, 0i64);
        for i in 0..N {
            if (m >> i) & 1 == 1 {
                ws += w[i];
                ss += skin[i];
            }
        }
        if ws >= q && ss < best.0 {
            best = (ss, m.count_ones() as usize);
        }
    }
    best
}

fn fewest_members(w: &[i64]) -> usize {
    let q = quorum_of(w.iter().sum());
    let mut v = w.to_vec();
    v.sort_by(|a, b| b.cmp(a));
    let mut acc = 0;
    for (i, x) in v.iter().enumerate() {
        acc += x;
        if acc >= q {
            return i + 1;
        }
    }
    N + 1
}

#[test]
fn uneven_committees_and_what_is_shown() {
    // Three committees, deposits withdrawn log-uniform from 1,000 to 8,000; the cap 2,000; in the improved form every member
    // pledges what it holds above the cap; in the first form the whole deposit is skin.
    let mut g = Rng::new(11);
    let k = 3;
    let committees: Vec<Vec<i64>> = (0..k).map(|_| (0..N).map(|_| (1_000.0 * 8f64.powf(g.f())) as i64).collect()).collect();
    let pledged: Vec<i64> = committees.iter().map(|r| r.iter().map(|d| (d - CAP).max(0)).sum()).collect();
    let all: i64 = pledged.iter().sum();
    println!("three committees of uneven deposits (1,000 to 8,000), the cap {CAP}; what the tool shows for each:");
    println!("  committee | fewest members of a quorum | the least skin of a quorum: first form | improved | pledged on it | eligible for NO on its charges | for YES (stamped, other committees')");
    for (i, r) in committees.iter().enumerate() {
        let w: Vec<i64> = r.iter().map(|d| (*d).min(CAP)).collect();
        let (c_first, n1) = cheapest_quorum(&w, r);
        let (c_impr, n2) = cheapest_quorum(&w, &w);
        println!("  {i} | {} | {c_first} ({n1} members) | {c_impr} ({n2} members) | {} | {} | {}", fewest_members(&w), pledged[i], all + J0, all - pledged[i]);
    }
    println!("  the first form shows more skin, but a quorum that plans moves its excess off its members first: what it stakes is the improved column in both");
}

#[test]
fn the_two_thirds_row() {
    let (fh, fa) = take_rates();
    let skin = (LIARS as i64 * CAP) as f64;
    println!("two thirds of the weight, false prices for 13 h: the gross under the lying committee above which the lie pays (honest owners | owners accomplices); the liars lose what the judge brings");
    println!("  as decided (built judge, nobody paid): with no standing honest stake the liars lose nothing and the lie pays at any gross; with {skin:.0} aged and standing unpaid, {:.0} | {:.0}, once a week (S2: a second lie runs unopposed)",
        (skin * (1.0 - REWARD)) / fh, (skin * (1.0 - REWARD)) / fa);
    println!("  improved form, pledges of one cap a member, J0 = {J0}:");
    println!("    k | custodian | honest eligible | liars eligible | verdicts true of 11 | the liars lose | pays above (honest owners) | (accomplices)");
    for k in [1usize, 3, 10] {
        for cust in [false, true] {
            let (h, l) = if cust {
                let (h, c) = custodian_pools(Form::Improved, k, 11.0 / 15.0, J0 as f64, true);
                (h as i64, c as i64)
            } else {
                let (h, _, l, _) = pools(Form::Improved, k, CAP, J0, 0, true);
                (h, l)
            };
            let r = lie(0.0, LIARS, CAP, h, CAP, l, true);
            let lose = -r.net;
            let line = |f: f64| if lose > 0.0 { format!("{:.0}", lose / f) } else { "any gross".to_string() };
            println!("    {k} | {} | {h} | {l} | {} | {lose:.0} | {} | {}", if cust { "11/15 of members and pledges, planned" } else { "none" }, r.true_verdicts, line(fh), line(fa));
            if !cust && k >= 3 {
                assert!(lose > skin * 0.99, "with three committees the improved form slashes the liars whole");
            }
        }
    }
    // One committee: the insiders undefended, and the dedicated stake that holds the row against a defence of a cap a
    // charge.
    let (h1, o1, _, _) = pools(Form::Improved, 1, CAP, J0, 0, true);
    let un = lie(0.0, LIARS, CAP, h1, o1, 0, true);
    println!("  one committee, the liars undefended: they lose {:.0}; the lie pays above {:.0} | {:.0}", -un.net, -un.net / fh, -un.net / fa);
    let mut j = 0i64;
    while lie(0.0, LIARS, CAP, j + 4 * CAP, CAP, LIARS as i64 * CAP, true).true_verdicts < LIARS {
        j += 500;
    }
    println!("  one committee, defended with a cap a charge: dedicated stake beside the four witnesses' pledges that holds every verdict: {j}");
    assert!(j > J0, "J0 alone holds one committee");
}
