//! Helpers of review A24H: a world of the 183 form at the engine, those of `sort_engine.rs`.
pub use std::cell::RefCell;
pub use std::collections::HashMap;

pub use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
pub use kaspa_consensus_core::Hash;
pub use kpf_protocol::bilateral::*;
pub use kpf_protocol::bilateral_build::{self as tb, bilateral_lib_genesis, bilateral_lib_names, bilateral_lib_scripts};
pub use kpf_protocol::cmarket::CMarket;
pub use kpf_protocol::cross::{XTerms, SIDE_A, SIDE_B};
pub use kpf_protocol::exit;
pub use kpf_protocol::oracle_build::{OBuilt, OLive, OPlan, OSigned};
pub use kpf_protocol::sort::{self, Out, OutSigns};
pub use kpf_protocol::state::{LONG, SHORT};
pub use kpf_protocol::thin_build::{hash_spk, LibScript, Payer};
pub use kpf_protocol::tx::{bv, KeySet, KeyUtxo, MIN_FEE_RATE};
pub use secp256k1::{Keypair, Secp256k1, SecretKey};


pub const KAS: i64 = 100_000_000;
pub const SC: i64 = 100_000_000;
/// 10 KAS a unit.
pub const P10: i64 = 1_000_000_000;
/// Where the positions land.
pub const LANDED: u64 = 6_000;

pub fn kp(seed: u8) -> Keypair {
    Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
}
pub fn xk(k: &Keypair) -> [u8; 32] {
    k.x_only_public_key().0.serialize()
}
pub fn op(n: u32) -> TransactionOutpoint {
    let mut b = [0u8; 32];
    b[..4].copy_from_slice(&n.to_le_bytes());
    b[31] = 0x5a;
    TransactionOutpoint { transaction_id: TransactionId::from_bytes(b), index: 0 }
}
pub fn fund_at(key: [u8; 32], n: u32, daa: u64) -> KeyUtxo {
    KeyUtxo { outpoint: op(10_000 + n), amount: 1_000 * KAS as u64, daa, key }
}

pub fn terms() -> XTerms {
    XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 }
}

pub struct W {
    /// K, X and Y, and three more keys for a second middle.
    pub k: Keypair,
    pub x: Keypair,
    pub y: Keypair,
    pub k2: Keypair,
    pub x2: Keypair,
    pub y2: Keypair,
    pub f: Keypair,
    pub keys: KeySet,
    pub lib: [u8; 32],
    pub genesis: kaspa_consensus_core::tx::Transaction,
    pub scripts: Vec<LibScript>,
    pub oid: Hash,
    pub m1: CMarket,
    pub m2: CMarket,
    /// The deepest stack each script input asked, over every transaction a test ran (where `measure`: the random test
    /// runs at the engine without the log, which is slow).
    pub most: RefCell<HashMap<String, usize>>,
    pub measure: std::cell::Cell<bool>,
}

pub fn world() -> W {
    let (k, x, y, k2, x2, y2, f) = (kp(1), kp(2), kp(3), kp(4), kp(5), kp(6), kp(9));
    let mut keys = KeySet::new();
    for z in [&k, &x, &y, &k2, &x2, &y2, &f] {
        keys.add_keypair(*z);
    }
    let cid = Hash::from_bytes([0x53; 32]);
    let m1 = CMarket::testnet(cid.as_bytes(), [0xc0; 32]);
    let m2 = CMarket::testnet(cid.as_bytes(), [0xc7; 32]);
    let funds = vec![KeyUtxo { amount: 2_000 * KAS as u64, ..fund_at(xk(&f), 1, LANDED) }];
    let (g, lib) = bilateral_lib_genesis(1, 13 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = bilateral_lib_scripts(&gs.tx, LANDED);
    W { k, x, y, k2, x2, y2, f, keys, lib, genesis: gs.tx, scripts, oid: Hash::from_bytes([0x52; 32]), m1, m2, most: RefCell::new(HashMap::new()), measure: std::cell::Cell::new(true) }
}

impl W {
    pub fn script(&self, name: &str) -> LibScript {
        kpf_protocol::split::any(&self.scripts, name).unwrap_or_else(|| panic!("{name}"))
    }
    pub fn tpl(&self, m: &CMarket) -> BilateralTerms {
        BilateralTerms { t: terms(), market: m.id(), committee: m.committee_id, scale: SC, price_max: m.p.price_max, dispute_period: 600, bond_bps: 1_000 }
    }
    /// The position a match writes of `long` long at `x` against `short`, marked or not, with `units` (of the scale SC)
    /// written into its leg (an order holds 20 whole units at the most; the margins and asks each test writes).
    pub fn matched(&self, m: &CMarket, long: &[u8; 32], short: &[u8; 32], units: i64, x: i64, marked: bool) -> Bilateral {
        let t = self.tpl(m);
        let l = BilateralOrder { tpl: t.hash(), owner: *long, direction: BilateralOrder::way_of(LONG, marked), left: SC, price: x, margin: 20 * KAS, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
        let s = BilateralOrder { owner: *short, direction: BilateralOrder::way_of(SHORT, marked), ..l };
        let mut x = bilateral_match(&t, &l, 20 * KAS, &s, 20 * KAS, SC, x).expect("the model's match").position;
        x.legs[0].size = units;
        x
    }
    pub fn live(&self, x: &Bilateral, held: i64, daa: u64, n: u32) -> OLive<Bilateral> {
        OLive { s: x.clone(), value: held as u64, id: Some(self.oid), op: op(n), daa }
    }
    pub fn at(&self, x: &Bilateral, n: u32) -> OLive<Bilateral> {
        self.live(x, x.pot(), LANDED, n)
    }
    pub fn payer<'a>(&self, who: &[u8; 32], funds: &'a [KeyUtxo]) -> Payer<'a> {
        Payer { funds, change_to: *who, rate: MIN_FEE_RATE }
    }
    /// The out of `p` and `q` by the tool's builder, K's coin of 1,000 KAS paying.
    pub fn out(&self, p: &OLive<Bilateral>, q: &OLive<Bilateral>, signs: OutSigns, n: u32) -> kpf_protocol::error::Result<(OBuilt, Out)> {
        let k = sort::middle_of(&p.s, &q.s).map(|m| m.k).unwrap_or(xk(&self.k));
        sort::bilateral_out(&self.lib, p, q, &self.script("KpfBiOut"), signs, 0, self.payer(&k, &[fund_at(k, n, LANDED)]))
    }
    /// The out of `p` and `q` as `o` writes it (a forgery), at the lock time `lock`.
    pub fn out_as(&self, p: &OLive<Bilateral>, q: &OLive<Bilateral>, o: &Out, signs: OutSigns, lock: i64, n: u32) -> OBuilt {
        let k = o.middle.k;
        sort::bilateral_out_as(&self.lib, p, q, &self.script("KpfBiOut"), o, signs, lock, self.payer(&k, &[fund_at(k, n, LANDED)])).expect("built")
    }
}

/// Why a transaction is refused: the builder, or the engine (the inputs that fail, the transaction-level errors).
#[derive(Debug)]
pub enum No {
    Builder(String),
    Engine(Vec<usize>, Vec<String>),
}

pub fn run(w: &W, b: &OBuilt) -> Result<OSigned, No> {
    let sg = b.sign(&w.keys).map_err(|e| No::Builder(e.to_string()))?;
    let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    if v.is_ok() {
        for (i, l) in b.input_labels.iter().enumerate().filter(|_| w.measure.get()) {
            if l.starts_with("Kpf") && l != "KpfObject" {
                let (_, d) = crate::stack::deepest_at(&sg, i);
                let mut m = w.most.borrow_mut();
                let e = m.entry(kpf_protocol::split::whole_label(l)).or_insert(0);
                *e = (*e).max(d);
            }
        }
        Ok(sg)
    } else {
        Err(No::Engine((0..sg.tx.inputs.len()).filter(|i| !v.input_ok(*i)).collect(), v.tx_errors.clone()))
    }
}
pub fn ok(w: &W, what: &str, b: &OBuilt) -> OSigned {
    run(w, b).unwrap_or_else(|e| panic!("{what}: {e:?}"))
}
pub fn accepted(w: &W, b: &OBuilt) -> bool {
    run(w, b).is_ok()
}
/// The engine refuses it at input `i` (2: the script of the out), for no reason that is no script's.
pub fn refused_at(w: &W, what: &str, b: &OBuilt, i: usize) {
    match run(w, b) {
        Err(No::Engine(inputs, tx)) => {
            let other: Vec<&String> = tx.iter().filter(|e| !e.starts_with("mass exceeds block limits")).collect();
            assert!(other.is_empty() && inputs.contains(&i), "{what}: refused, but at {inputs:?} {tx:?}");
        }
        Err(No::Builder(m)) => panic!("{what}: the builder, not the engine, refused it: {m}"),
        Ok(_) => panic!("{what}: ACCEPTED"),
    }
}
pub fn set_spk(w: &W, b: &OBuilt, i: usize, h: &[u8; 32]) -> OBuilt {
    let mut c = b.clone();
    c.tx.outputs[i].script_public_key = hash_spk(&w.lib, h);
    c
}
pub fn with_arg(b: &OBuilt, input: usize, i: usize, a: kpf_protocol::tx::Arg) -> OBuilt {
    let mut c = b.clone();
    match &mut c.plans[input] {
        OPlan::Contract { args, .. } => args[i] = a,
        _ => panic!("input {input} is not a script"),
    }
    c
}
pub fn shown(x: &OLive<Bilateral>) -> Shown<'_> {
    sort::shown(x)
}

/// One pair of positions of K, by numbers: K long in P (else short), K's letter in P and in Q (A or B: a position
/// written turned where the match would put K at the other letter), the units and entries, the four margins, the four
/// asks (X's of K, K's of X, Y's of K, K's of Y), the marks.
#[derive(Clone, Copy, Debug)]
pub struct Case {
    pub long_in_p: bool,
    pub kp: i64,
    pub kq: i64,
    pub up: i64,
    pub uq: i64,
    pub ep: i64,
    pub eq: i64,
    pub mkp: i64,
    pub mx: i64,
    pub mkq: i64,
    pub my: i64,
    pub ax: i64,
    pub bx: i64,
    pub ay: i64,
    pub by: i64,
    pub mark_p: bool,
    pub mark_q: bool,
}

/// 2.1's example: K long 10 at 10.00 against X (K 5.6 KAS, X 10) and short 10 at 10.02 against Y (K 5.6, Y 10), every ask
/// the maintenance of its notional.
pub fn example() -> Case {
    Case { long_in_p: true, kp: SIDE_A, kq: SIDE_B, up: 10 * SC, uq: 10 * SC, ep: P10, eq: P10 + P10 / 500, mkp: 560_000_000, mx: 10 * KAS, mkq: 560_000_000, my: 10 * KAS, ax: 5 * KAS, bx: 5 * KAS, ay: 501_000_000, by: 501_000_000, mark_p: true, mark_q: true }
}

/// Sets `key`'s margin and ask in `x`.
pub fn set_side(x: &mut Bilateral, key: &[u8; 32], margin: i64, ask: i64) {
    if x.a_key == *key {
        x.a_margin = margin;
        x.a_counter_margin = ask;
    } else {
        assert_eq!(x.b_key, *key);
        x.b_margin = margin;
        x.b_counter_margin = ask;
    }
}

/// P and Q of the case, between the keys `k`, `x` and `y`, with births of their own.
pub fn pq_of(w: &W, c: &Case, k: &[u8; 32], x: &[u8; 32], y: &[u8; 32]) -> (Bilateral, Bilateral) {
    let m = &w.m1;
    let mut p = if c.long_in_p { w.matched(m, k, x, c.up, c.ep, c.mark_p) } else { w.matched(m, x, k, c.up, c.ep, c.mark_p) };
    let mut q = if c.long_in_p { w.matched(m, y, k, c.uq, c.eq, c.mark_q) } else { w.matched(m, k, y, c.uq, c.eq, c.mark_q) };
    if (p.a_key == *k) != (c.kp == SIDE_A) {
        p = p.turned();
    }
    if (q.a_key == *k) != (c.kq == SIDE_A) {
        q = q.turned();
    }
    set_side(&mut p, k, c.mkp, c.bx);
    set_side(&mut p, x, c.mx, c.ax);
    set_side(&mut q, k, c.mkq, c.by);
    set_side(&mut q, y, c.my, c.ay);
    p.birth = [[0x11; 8], [0x12; 8]];
    q.birth = [[0x21; 8], [0x22; 8]];
    (p, q)
}
pub fn pq(w: &W, c: &Case) -> (Bilateral, Bilateral) {
    pq_of(w, c, &xk(&w.k), &xk(&w.x), &xk(&w.y))
}
