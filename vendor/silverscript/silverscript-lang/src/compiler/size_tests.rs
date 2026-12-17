//! KPF: the size rewrites (`CompileOptions::optimize_size`) give scripts of the same effect. Contracts that exercise
//! each rewrite (IF joins, ROLL reorderings, locals dropped in a sweep, expressions inlined, constants folded, the last
//! read of a binding moved, the peephole pass) are compiled both ways and run in the engine on random inputs: each
//! accepts exactly what the other accepts, and the optimized one is shorter.

use rand::{Rng, SeedableRng};
use silverscript_abi::{ArtifactValue, SilAbiArtifact, encode_contract_entry_sig_script};

use kaspa_consensus_core::hashing::sighash::SigHashReusedValuesUnsync;
use kaspa_consensus_core::tx::PopulatedTransaction;
use kaspa_txscript::caches::Cache;
use kaspa_txscript::{EngineFlags, TxScriptEngine};

use super::{CompileOptions, compile_to_sil_abi_artifact_with_options};

const ARITH: &str = r#"pragma silverscript ^0.1.0;
contract Arith(int init_v) {
    int v = init_v;
    int constant BASE = 3 * 4;
    function sq(int a) : int { return a * a; }
    function addw(int a, int b) : int { int w = a + b; return w * 2; }
    function chk(int a, int b) { require(a + b >= 0); }
    entry run(int a, int b, int c, int expect) {
        require(v == 1);
        int x = a;
        int y = b + BASE;
        if (a > b) {
            x = sq(a - b);
            y = y + 1;
        } else {
            int t = c * 2;
            y = t + sq(c);
        }
        if (c > 0) { x = x + addw(b, c); }
        int z = 0;
        for (i, 0, 3, 3) {
            if (i < c % 3) { z = z + i * a; }
        }
        chk(x * x, 1);
        int u = x - y;
        int w = u + z;
        if (w > 100) { u = 0 - u; }
        int r = x * 7 + y - z + (5 + 6) * 2 + u;
        require(r == expect);
    }
}
"#;

fn arith_reference(a: i64, b: i64, c: i64) -> i64 {
    let (mut x, mut y) = (a, b + 12);
    if a > b {
        x = (a - b) * (a - b);
        y += 1;
    } else {
        y = c * 2 + c * c;
    }
    if c > 0 {
        x += (b + c) * 2;
    }
    let mut z = 0;
    for i in 0..3 {
        if i < c % 3 {
            z += i * a;
        }
    }
    let mut u = x - y;
    if u + z > 100 {
        u = -u;
    }
    x * 7 + y - z + 22 + u
}

const BYTES: &str = r#"pragma silverscript ^0.1.0;
contract Bytes(int init_v) {
    int v = init_v;
    int constant AT = 2;
    function i9(int c) : byte[] { return byte[](0x08) + byte[](c as byte[8]); }
    function iAt(byte[] b, int at) : int { return int(byte[8](b.slice(at, at + 8))); }
    function p33(byte[32] h) : byte[] { return byte[](0x20) + byte[](h); }
    function wof(int u, int x, int sc) : int {
        int w = (u / sc) * x + (u % sc) * (x / sc) + ((u % sc) * (x % sc)) / sc;
        return w;
    }
    entry run(byte[] data, int k, byte[] expect) {
        require(data.length == 24);
        require(k >= 0);
        require(k <= 20);
        int a = iAt(data, 0);
        int b = iAt(data, 8);
        int c = iAt(data, AT * 8);
        int m = a;
        if (b > m) { m = b; }
        if (c > m) { m = c; }
        int s = 0;
        if (k == 1) {
            s = a + b;
        } else {
            if (k == 2) { s = b + c; } else { s = a + c; }
        }
        int q = wof(k + 7, 13, 4);
        byte[] out = p33(byte[32](data + data.slice(0, 8))) + i9(m) + i9(s) + i9(q) + data.slice(k, k + 3);
        require(out.length == 33 + 27 + 3);
        require(out == expect);
    }
}
"#;

fn le8(v: i64) -> [u8; 8] {
    v.to_le_bytes()
}

fn bytes_reference(data: &[u8], k: i64) -> Vec<u8> {
    let at = |i: usize| i64::from_le_bytes(data[i..i + 8].try_into().unwrap());
    let (a, b, c) = (at(0), at(8), at(16));
    let m = a.max(b).max(c);
    let s = match k {
        1 => a + b,
        2 => b + c,
        _ => a + c,
    };
    let (u, x, sc) = (k + 7, 13, 4);
    let q = (u / sc) * x + (u % sc) * (x / sc) + ((u % sc) * (x % sc)) / sc;
    let mut out = vec![0x20];
    out.extend_from_slice(data);
    out.extend_from_slice(&data[..8]);
    for n in [m, s, q] {
        out.push(0x08);
        out.extend(le8(n));
    }
    out.extend_from_slice(&data[k as usize..k as usize + 3]);
    out
}

fn compile(src: &str, optimize_size: bool) -> SilAbiArtifact {
    let options = CompileOptions { optimize_size, ..Default::default() };
    compile_to_sil_abi_artifact_with_options(src, &[ArtifactValue::Int(1)], options).expect("compiles")
}

fn code(a: &SilAbiArtifact) -> Vec<u8> {
    a.contracts.values().next().expect("one contract").compiled.bytecode.clone()
}

/// Whether the entry `run` of `a` accepts `args`, run as one script (its arguments pushed, then its code).
fn accepts(a: &SilAbiArtifact, contract: &str, args: &[ArtifactValue]) -> bool {
    let mut script = encode_contract_entry_sig_script(a, contract, "run", args).expect("encode");
    script.extend(code(a));
    let reused = SigHashReusedValuesUnsync::new();
    let cache = Cache::new(16);
    let mut engine = TxScriptEngine::<PopulatedTransaction, SigHashReusedValuesUnsync>::from_script(&script, &reused, &cache, EngineFlags::default());
    engine.execute().is_ok()
}

#[test]
fn arithmetic_and_branches_accept_the_same() {
    let (plain, small) = (compile(ARITH, false), compile(ARITH, true));
    assert!(code(&small).len() < code(&plain).len(), "{} < {}", code(&small).len(), code(&plain).len());
    let mut rng = rand::rngs::StdRng::seed_from_u64(7);
    for _ in 0..200 {
        let (a, b, c) = (rng.gen_range(-50..50), rng.gen_range(-50..50), rng.gen_range(-5..8));
        let r = arith_reference(a, b, c);
        for (expect, want) in [(r, true), (r + 1, false), (r - 7, false)] {
            let args = [ArtifactValue::Int(a), ArtifactValue::Int(b), ArtifactValue::Int(c), ArtifactValue::Int(expect)];
            assert_eq!(accepts(&plain, "Arith", &args), want, "plain {a} {b} {c} {expect}");
            assert_eq!(accepts(&small, "Arith", &args), want, "optimized {a} {b} {c} {expect}");
        }
    }
}

#[test]
fn bytes_slices_and_inlined_helpers_accept_the_same() {
    let (plain, small) = (compile(BYTES, false), compile(BYTES, true));
    assert!(code(&small).len() < code(&plain).len(), "{} < {}", code(&small).len(), code(&plain).len());
    let mut rng = rand::rngs::StdRng::seed_from_u64(11);
    for _ in 0..200 {
        let mut data = vec![0u8; 24];
        for i in 0..3 {
            data[8 * i..8 * i + 8].copy_from_slice(&le8(rng.gen_range(0..1_000_000)));
        }
        let k = rng.gen_range(0..=20);
        let good = bytes_reference(&data, k);
        let mut bad = good.clone();
        let flip = rng.gen_range(0..bad.len());
        bad[flip] ^= 1;
        for (expect, want) in [(good.clone(), true), (bad, false), (good[1..].to_vec(), false)] {
            let args = [ArtifactValue::Bytes(data.clone()), ArtifactValue::Int(k), ArtifactValue::Bytes(expect)];
            assert_eq!(accepts(&plain, "Bytes", &args), want, "plain k {k}");
            assert_eq!(accepts(&small, "Bytes", &args), want, "optimized k {k}");
        }
        // Data of another length, and k past its range, are refused by both.
        for (d, k) in [(data[..23].to_vec(), 1), (data.clone(), 21)] {
            let args = [ArtifactValue::Bytes(d), ArtifactValue::Int(k), ArtifactValue::Bytes(good.clone())];
            assert!(!accepts(&plain, "Bytes", &args) && !accepts(&small, "Bytes", &args));
        }
    }
}

/// A binding read for the last time inside a branch is not moved there; one read for the last time in a condition is.
#[test]
fn a_binding_last_read_in_a_branch_stays_bound_on_both_paths() {
    let src = r#"pragma silverscript ^0.1.0;
contract Last(int init_v) {
    int v = init_v;
    entry run(int a, int b, int expect) {
        int t = a * 3;
        int u = b + 1;
        int r = 0;
        if (u > 5) { r = t; } else { r = u * 2; }
        if (t > 9) { r = r + 1; }
        require(r == expect);
    }
}
"#;
    let (plain, small) = (compile(src, false), compile(src, true));
    for a in -4..8 {
        for b in -2..9 {
            let (t, u) = (a * 3, b + 1);
            let mut r = if u > 5 { t } else { u * 2 };
            if t > 9 {
                r += 1;
            }
            for (expect, want) in [(r, true), (r + 1, false)] {
                let args = [ArtifactValue::Int(a), ArtifactValue::Int(b), ArtifactValue::Int(expect)];
                assert_eq!(accepts(&plain, "Last", &args), want);
                assert_eq!(accepts(&small, "Last", &args), want);
            }
        }
    }
}

/// Without the option the compiler emits what it emitted before: the rewrites are off by default.
#[test]
fn the_default_options_change_nothing() {
    assert!(!CompileOptions::default().optimize_size);
    let plain = code(&compile(ARITH, false));
    let default = code(&compile_to_sil_abi_artifact_with_options(ARITH, &[ArtifactValue::Int(1)], CompileOptions::default()).unwrap());
    assert_eq!(plain, default);
}

/// An argument an inlined body does not read is still evaluated, so that its failure fails the script; one read twice
/// is evaluated once.
#[test]
fn an_inlined_call_evaluates_every_argument() {
    let src = r#"pragma silverscript ^0.1.0;
contract Args(int init_v) {
    int v = init_v;
    function first(int a, int b) : int { return a; }
    function twice(int a) : int { return a + a; }
    entry run(int x, int y, int expect) {
        int r = first(x, 10 / y) + twice(x * y - 1);
        require(r == expect);
    }
}
"#;
    let (plain, small) = (compile(src, false), compile(src, true));
    for x in -3..4 {
        for y in -2..3 {
            let ok = y != 0;
            let r = if ok { x + 2 * (x * y - 1) } else { 0 };
            for (expect, want) in [(r, ok), (r + 1, false)] {
                let args = [ArtifactValue::Int(x), ArtifactValue::Int(y), ArtifactValue::Int(expect)];
                assert_eq!(accepts(&plain, "Args", &args), want, "plain {x} {y}");
                assert_eq!(accepts(&small, "Args", &args), want, "optimized {x} {y}");
            }
        }
    }
}
