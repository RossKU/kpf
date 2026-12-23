//! KPF, docs/REVIEW-COMPILER-6.md: random small contracts compiled with `CompileOptions::optimize_size` and without it,
//! both run in the script engine as input 0 of one transaction on witnesses an attacker may choose (numbers of any
//! encoding up to and past eight bytes, negative zeros, booleans that are neither 0 nor 1, byte strings of the wrong
//! length). Both must refuse, or both accept and leave the same stack.
//!
//! Bounded by default. `SIZE_DIFF_CONTRACTS`, `SIZE_DIFF_WITNESSES`, `SIZE_DIFF_SEED` and `SIZE_DIFF_THREADS` widen it.

use std::fmt::Write as _;

use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

use kaspa_consensus_core::hashing::sighash::SigHashReusedValuesUnsync;
use kaspa_consensus_core::subnets::SUBNETWORK_ID_NATIVE;
use kaspa_consensus_core::tx::{
    PopulatedTransaction, ScriptPublicKey, Transaction, TransactionId, TransactionInput, TransactionOutpoint, TransactionOutput,
    UtxoEntry,
};
use kaspa_txscript::caches::Cache;
use kaspa_txscript::{EngineCtx, EngineFlags, TxScriptEngine};
use silverscript_abi::{ArtifactValue, SilAbiArtifact};
use silverscript_lang::compiler::{CompileOptions, compile_to_sil_abi_artifact_with_options};

fn compile(src: &str, ctor: &[i64], optimize_size: bool) -> Result<SilAbiArtifact, String> {
    let options = CompileOptions { optimize_size, allow_entrypoint_return: true, ..Default::default() };
    let ctor: Vec<ArtifactValue> = ctor.iter().map(|v| ArtifactValue::Int(*v)).collect();
    compile_to_sil_abi_artifact_with_options(src, &ctor, options).map_err(|e| format!("{e}"))
}

fn code_and_tag(a: &SilAbiArtifact) -> (Vec<u8>, [u8; 4]) {
    let c = a.contracts.values().next().expect("one contract");
    (c.compiled.bytecode.clone(), *c.entries["run"].dispatch_tag.as_bytes())
}

/// The canonical push of any bytes.
fn push(out: &mut Vec<u8>, data: &[u8]) {
    match data.len() {
        0 => out.push(0),
        n @ 1..=75 => out.push(n as u8),
        n => out.extend([0x4c, u8::try_from(n).expect("a short witness")]),
    }
    out.extend_from_slice(data);
}

/// What a script does with a witness, run as input 0 of a transaction of two inputs and three outputs: its stack and script units, or nothing where it refuses.
fn run(code: &[u8], tag: &[u8; 4], witness: &[Vec<u8>]) -> Option<(Vec<Vec<u8>>, u64)> {
    let mut sig = vec![];
    witness.iter().for_each(|w| push(&mut sig, w));
    push(&mut sig, tag);
    let op = |n: u8| TransactionOutpoint { transaction_id: TransactionId::from_bytes([n; 32]), index: n as u32 };
    let spk = |n: u8| ScriptPublicKey::new(0, [&[0x20u8][..], &[n; 32], &[0xac]].concat().into());
    let input = |n: u8, sig: Vec<u8>| TransactionInput::new_with_compute_budget(op(n), sig, 0, 0);
    let tx = Transaction::new(
        1,
        vec![input(1, vec![0x51; 9]), input(2, vec![0x52; 5])],
        vec![TransactionOutput::new(7, spk(3)), TransactionOutput::new(1000, spk(4)), TransactionOutput::new(3, spk(3))],
        0,
        SUBNETWORK_ID_NATIVE,
        0,
        vec![1, 2, 3, 4],
    );
    let entries = vec![UtxoEntry::new(900, spk(3), 5, false, None), UtxoEntry::new(200, spk(4), 6, false, None)];
    let populated = PopulatedTransaction::new(&tx, entries);
    let mine = input(1, sig);
    let entry = UtxoEntry::new(900, ScriptPublicKey::new(0, code.to_vec().into()), 5, false, None);
    let (reused, cache) = (SigHashReusedValuesUnsync::new(), Cache::new(16));
    let vm = || {
        let ctx = EngineCtx::new(&cache).with_reused(&reused);
        TxScriptEngine::from_transaction_input(&populated, &mine, 0, &entry, ctx, EngineFlags::default())
    };
    let mut verdict = vm();
    verdict.execute().ok()?;
    let units = verdict.used_script_units().0;
    let stack = vm().execute_and_return_stacks().ok()?.dstack.iter().map(|e| e.to_vec()).collect();
    Some((stack, units))
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Ty {
    Int,
    Bool,
    Bytes,
    Bytes8,
    Byte,
    Temporal,
}

impl Ty {
    fn name(self) -> &'static str {
        match self {
            Ty::Int => "int",
            Ty::Bool => "bool",
            Ty::Bytes => "byte[]",
            Ty::Bytes8 => "byte[8]",
            Ty::Byte => "byte",
            Ty::Temporal => "temporal",
        }
    }
}

#[derive(Clone)]
struct Var {
    name: String,
    ty: Ty,
    assignable: bool,
}

struct Gen {
    rng: StdRng,
    fresh: usize,
    /// Functions of one return, or of a body and a return: name, parameters, result.
    functions: Vec<(String, Vec<Ty>, Option<Ty>)>,
}

impl Gen {
    fn p(&mut self, percent: u32) -> bool {
        self.rng.gen_range(0..100) < percent
    }
    fn name(&mut self, head: &str) -> String {
        self.fresh += 1;
        format!("{head}{}", self.fresh)
    }
    fn var(&mut self, scope: &[Var], ty: Ty, assignable: bool) -> Option<String> {
        let mut of: Vec<&Var> = scope.iter().filter(|v| v.ty == ty && (v.assignable || !assignable)).collect();
        // The three the contract's constructor fixes, less often than what the witness moves.
        let fixed = |v: &&Var| matches!(v.name.as_str(), "field" | "K" | "MODE");
        if of.iter().any(|v| !fixed(v)) && self.p(85) {
            of.retain(|v| !fixed(v));
        }
        if of.is_empty() { None } else { Some(of[self.rng.gen_range(0..of.len())].name.clone()) }
    }
    fn number(&mut self) -> String {
        const SOME: [&str; 16] =
            ["0", "0", "0", "1", "1", "2", "3", "5", "8", "16", "17", "127", "128", "256", "-1", "(0 - 5)"];
        SOME[self.rng.gen_range(0..SOME.len())].to_string()
    }

    fn expr(&mut self, scope: &[Var], ty: Ty, depth: usize) -> String {
        if depth == 0 || self.p(25) {
            if self.p(80)
                && let Some(v) = self.var(scope, ty, false)
            {
                return v;
            }
            return match ty {
                Ty::Int => self.number(),
                Ty::Bool => (if self.p(50) { "true" } else { "false" }).to_string(),
                Ty::Bytes => (if self.p(50) { "byte[](0x0102)" } else { "byte[](0x00)" }).to_string(),
                Ty::Bytes8 => format!("(({}) as byte[8])", self.number()),
                Ty::Byte => (if self.p(50) { "byte(1)" } else { "byte(0)" }).to_string(),
                Ty::Temporal => format!("temporal({})", self.number()),
            };
        }
        let d = depth - 1;
        let callable: Vec<(String, Vec<Ty>, Option<Ty>)> = self.functions.iter().filter(|f| f.2 == Some(ty)).cloned().collect();
        if !callable.is_empty() && self.p(12) {
            let (name, params, _) = callable[self.rng.gen_range(0..callable.len())].clone();
            let args: Vec<String> = params.iter().map(|t| self.expr(scope, *t, d.min(1))).collect();
            return format!("{name}({})", args.join(", "));
        }
        match ty {
            Ty::Int => match self.rng.gen_range(0..23) {
                0..=8 => {
                    let op = ["+", "+", "-", "-", "*", "/", "%"][self.rng.gen_range(0..7)];
                    format!("({} {op} {})", self.expr(scope, Ty::Int, d), self.expr(scope, Ty::Int, d))
                }
                9 => format!("({} + 0)", self.expr(scope, Ty::Int, d)),
                10 => format!("({} * 1)", self.expr(scope, Ty::Int, d)),
                11 => format!("({} * 0)", self.expr(scope, Ty::Int, d)),
                12 => format!("(0 - {})", self.expr(scope, Ty::Int, d)),
                13 => format!("(-{})", self.expr(scope, Ty::Int, 0).replace('-', "0 - ").replace("0 - 1", "(0 - 1)")),
                14 => format!("({}).length", self.expr(scope, Ty::Bytes, d)),
                15 if self.p(30) => format!("int(byte[8]({}))", self.expr(scope, Ty::Bytes, d)),
                15 => format!("int({})", self.expr(scope, Ty::Bytes8, d)),
                16 => format!("({} as int)", self.expr(scope, Ty::Bool, d)),
                17 => format!("{}({})", if self.p(50) { "signed" } else { "unsigned" }, self.expr(scope, Ty::Byte, d)),
                18 => format!("tx.outputs[{}].value", self.index(scope, d)),
                19 => format!("tx.inputs[{} % 2].value", self.index(scope, d)),
                20 => format!("({} ? {} : {})", self.expr(scope, Ty::Bool, d), self.expr(scope, Ty::Int, d), self.expr(scope, Ty::Int, d)),
                21 => format!("int[2]{{{}, {}}}.length", self.expr(scope, Ty::Int, d), self.expr(scope, Ty::Int, d)),
                _ => format!("int[3]{{{}, {}, 2}}[{}]", self.expr(scope, Ty::Int, d), self.expr(scope, Ty::Int, d), self.index(scope, d)),
            },
            Ty::Bool => match self.rng.gen_range(0..12) {
                0..=5 => {
                    let op = ["==", "!=", "<", "<=", ">", ">="][self.rng.gen_range(0..6)];
                    format!("({} {op} {})", self.expr(scope, Ty::Int, d), self.expr(scope, Ty::Int, d))
                }
                6 | 7 => {
                    let op = if self.p(50) { "&&" } else { "||" };
                    format!("({} {op} {})", self.expr(scope, Ty::Bool, d), self.expr(scope, Ty::Bool, d))
                }
                8 => format!("(!{})", self.expr(scope, Ty::Bool, d)),
                9 => format!("({} == {})", self.expr(scope, Ty::Bytes, d), self.expr(scope, Ty::Bytes, d)),
                10 => format!("({} != {})", self.expr(scope, Ty::Bool, d), self.expr(scope, Ty::Bool, d)),
                _ => format!("({} == {})", self.expr(scope, Ty::Byte, d), self.expr(scope, Ty::Byte, d)),
            },
            Ty::Bytes => match self.rng.gen_range(0..9) {
                0..=2 => format!("({} + {})", self.expr(scope, Ty::Bytes, d), self.expr(scope, Ty::Bytes, d)),
                3 | 4 => format!("byte[]({})", self.expr(scope, Ty::Bytes8, d)),
                5 if self.p(30) => format!("byte[]({})", self.expr(scope, Ty::Bool, d)),
                5 => format!("byte[]({})", self.expr(scope, Ty::Byte, d)),
                6 => format!("({} + byte[](0x0102)).slice(0, {})", self.expr(scope, Ty::Bytes, d), self.index(scope, d)),
                7 => format!("byte[](blake2b({}))", self.expr(scope, Ty::Bytes, d)),
                _ => format!("byte[](new ScriptPubKeyP2SHFromRedeemScript({}))", self.expr(scope, Ty::Bytes, d)),
            },
            Ty::Bytes8 => match self.rng.gen_range(0..4) {
                0..=2 => format!("(({}) as byte[8])", self.expr(scope, Ty::Int, d)),
                _ => {
                    let at = self.index(scope, 0);
                    let of = self.expr(scope, Ty::Bytes, d);
                    format!("byte[8](({of} + byte[](blake2b(byte[](0x01)))).slice({at}, {at} + 8))")
                }
            },
            Ty::Temporal if self.p(50) => format!("temporal({})", self.expr(scope, Ty::Int, d)),
            Ty::Temporal => match self.var(scope, Ty::Temporal, false) {
                Some(v) if self.p(80) => v,
                _ => format!("temporal({})", self.number()),
            },
            Ty::Byte => match self.rng.gen_range(0..3) {
                0 => format!("(({} % 100) as byte)", self.expr(scope, Ty::Int, d)),
                _ => format!("blake2b({})[{}]", self.expr(scope, Ty::Bytes, d), self.index(scope, d)),
            },
        }
    }

    /// A number likely, and not surely, to be an index.
    fn index(&mut self, scope: &[Var], depth: usize) -> String {
        match self.rng.gen_range(0..9) {
            0..=5 => self.rng.gen_range(0..3).to_string(),
            6 => self.expr(scope, Ty::Int, 0),
            _ => {
                let e = self.expr(scope, Ty::Int, depth);
                format!("(({e} * {e}) % 2)")
            }
        }
    }

    fn any_type(&mut self) -> Ty {
        [Ty::Int, Ty::Int, Ty::Int, Ty::Int, Ty::Bool, Ty::Bytes, Ty::Bytes8, Ty::Byte, Ty::Temporal][self.rng.gen_range(0..9)]
    }

    fn define(&mut self, scope: &mut Vec<Var>, out: &mut String, pad: &str, ty: Ty, expr: String) -> String {
        let name = self.name("v");
        let _ = writeln!(out, "{pad}{} {name} = {expr};", ty.name());
        scope.push(Var { name: name.clone(), ty, assignable: true });
        name
    }

    /// Statements of a block; what they define ends with it.
    fn block(&mut self, scope: &[Var], n: usize, nest: usize, pad: &str) -> String {
        let mut scope = scope.to_vec();
        let mut out = String::new();
        self.statements(&mut scope, &mut out, n, nest, pad);
        out
    }

    fn statements(&mut self, scope: &mut Vec<Var>, out: &mut String, n: usize, nest: usize, pad: &str) {
        let inner = format!("{pad}    ");
        for _ in 0..n {
            match self.rng.gen_range(0..40) {
                0..=4 => {
                    let ty = self.any_type();
                    let e = self.expr(scope, ty, 3);
                    self.define(scope, out, pad, ty, e);
                }
                5..=8 => {
                    let ty = self.any_type();
                    if let Some(x) = self.var(scope, ty, true) {
                        let e = self.expr(scope, ty, 3);
                        let _ = writeln!(out, "{pad}{x} = {e};");
                    }
                }
                // A constant local, or one assigned over later.
                9 | 10 => {
                    let e = self.number();
                    let x = self.define(scope, out, pad, Ty::Int, e);
                    if self.p(40) {
                        let e = self.expr(scope, Ty::Int, 2);
                        let _ = writeln!(out, "{pad}{x} = {e};");
                    }
                }
                // A flag.
                11 | 12 => {
                    let (first, then) = if self.p(80) { ("0", "1") } else { ("1", "0") };
                    let byte = self.p(20);
                    let x = self.define(scope, out, pad, if byte { Ty::Byte } else { Ty::Int }, first.to_string());
                    if byte {
                        scope.last_mut().expect("just defined").assignable = false;
                    }
                    for _ in 0..self.rng.gen_range(1..3) {
                        let c = self.expr(scope, Ty::Bool, 2);
                        let _ = writeln!(out, "{pad}if ({c}) {{ {x} = {then}; }}");
                    }
                }
                // The greater, the lesser, the size.
                13..=15 => {
                    if let Some(x) = self.var(scope, Ty::Int, true) {
                        let e = self.expr(scope, Ty::Int, 1);
                        let op = ["<", "<=", ">", ">="][self.rng.gen_range(0..4)];
                        let _ = match self.rng.gen_range(0..3) {
                            0 => writeln!(out, "{pad}if ({x} {op} {e}) {{ {x} = {e}; }}"),
                            1 => writeln!(out, "{pad}if ({e} {op} {x}) {{ {x} = {e}; }}"),
                            _ => writeln!(out, "{pad}if ({x} {op} 0) {{ {x} = 0 - {x}; }}"),
                        };
                    }
                }
                // Bounds of one number, one after the other.
                16..=19 => {
                    if let Some(x) = self.var(scope, Ty::Int, false) {
                        for _ in 0..self.rng.gen_range(2..5) {
                            let (op, k) = if self.p(50) {
                                ([">=", ">"][self.rng.gen_range(0..2)], -self.rng.gen_range(0..4) * 40)
                            } else {
                                (["<=", "<"][self.rng.gen_range(0..2)], self.rng.gen_range(1..5) * 40)
                            };
                            let _ = writeln!(out, "{pad}require({x} {op} {k});");
                        }
                    }
                }
                20 => {
                    let e = self.expr(scope, Ty::Bool, 3);
                    let _ = if self.p(90) { writeln!(out, "{pad}require({e} || true);") } else { writeln!(out, "{pad}require({e});") };
                }
                21..=24 if nest > 0 => {
                    let c = if self.p(20) { "MODE == 1".to_string() } else { self.expr(scope, Ty::Bool, 2) };
                    let n = self.rng.gen_range(1..4);
                    let then = self.block(scope, n, nest - 1, &inner);
                    let _ = write!(out, "{pad}if ({c}) {{\n{then}{pad}}}");
                    if self.p(50) {
                        let other = self.block(scope, n, nest - 1, &inner);
                        let _ = write!(out, " else {{\n{other}{pad}}}");
                    }
                    out.push('\n');
                }
                // A variable both ways assign first.
                25 => {
                    let ty = if self.p(50) { Ty::Int } else { Ty::Bool };
                    let first = if ty == Ty::Int { "0" } else { "false" };
                    let c = self.expr(scope, Ty::Bool, 2);
                    let (a, b) = (self.expr(scope, ty, 2), self.expr(scope, ty, 2));
                    let x = self.define(scope, out, pad, ty, first.to_string());
                    let _ = writeln!(out, "{pad}if ({c}) {{ {x} = {a}; }} else {{ {{ {x} = {b}; }} }}");
                }
                26 | 27 if nest > 0 => {
                    let n = self.rng.gen_range(1..4);
                    let body = self.block(scope, n, nest - 1, &inner);
                    let _ = writeln!(out, "{pad}{{\n{body}{pad}}}");
                }
                28..=30 if nest > 0 => {
                    let i = self.name("i");
                    let start = self.rng.gen_range(-1..3);
                    let most = self.rng.gen_range(1..4);
                    let end = match self.rng.gen_range(0..4) {
                        0 => (start + self.rng.gen_range(0..=most)).to_string().replace('-', "0 - "),
                        1 => self.expr(scope, Ty::Int, 1),
                        _ => format!("{} % {}", self.expr(scope, Ty::Int, 1), start.max(0) + most + 1),
                    };
                    let start = if self.p(85) { start.to_string() } else { self.expr(scope, Ty::Int, 0) };
                    let mut within = scope.clone();
                    within.push(Var { name: i.clone(), ty: Ty::Int, assignable: false });
                    let n = self.rng.gen_range(1..3);
                    let body = self.block(&within, n, nest - 1, &inner);
                    let _ = writeln!(out, "{pad}for ({i}, {start}, {end}, {most}) {{\n{body}{pad}}}");
                }
                // A split, a pair a function returns, an array of numbers, a lock.
                31 | 32 => {
                    let (of, at) = (self.expr(scope, Ty::Bytes, 2), self.index(scope, 1));
                    let (a, b) = (self.name("v"), self.name("v"));
                    let _ = writeln!(out, "{pad}byte[] {a}, byte[] {b} = ({of} + byte[](0x0102)).split({at});");
                    for name in [a, b] {
                        scope.push(Var { name, ty: Ty::Bytes, assignable: true });
                    }
                }
                33 | 34 => {
                    let (x, y) = (self.expr(scope, Ty::Int, 2), self.expr(scope, Ty::Bool, 2));
                    let (a, b) = (self.name("v"), self.name("v"));
                    let _ = writeln!(out, "{pad}(int {a}, bool {b}) = pair({x}, {y});");
                    scope.push(Var { name: a, ty: Ty::Int, assignable: true });
                    scope.push(Var { name: b, ty: Ty::Bool, assignable: true });
                }
                35 => {
                    let (x, y, i) = (self.expr(scope, Ty::Int, 2), self.expr(scope, Ty::Int, 1), self.index(scope, 1));
                    let (a, v) = (self.name("v"), self.name("v"));
                    let _ = writeln!(out, "{pad}int[] {a} = int[]{{{x}, {y}}};\n{pad}{a} = {a}.append({y});\n{pad}int {v} = {a}[{i}] + {a}.length;");
                    scope.push(Var { name: v, ty: Ty::Int, assignable: true });
                }
                36 => {
                    let e = self.expr(scope, Ty::Int, 1);
                    let what = if self.p(50) { "this.ageDaa" } else { "tx.daa" };
                    let _ = writeln!(out, "{pad}require({what} >= {e} * 0);");
                }
                // The later and the earlier of two times.
                37 | 38 => {
                    if let Some(x) = self.var(scope, Ty::Temporal, true) {
                        let e = self.expr(scope, Ty::Temporal, 1);
                        let op = ["<", "<=", ">", ">="][self.rng.gen_range(0..4)];
                        let _ = writeln!(out, "{pad}if ({x} {op} {e}) {{ {x} = {e}; }}");
                    }
                }
                _ => {
                    let void: Vec<(String, Vec<Ty>, Option<Ty>)> = self.functions.iter().filter(|f| f.2.is_none()).cloned().collect();
                    if !void.is_empty() {
                        let (name, params, _) = void[self.rng.gen_range(0..void.len())].clone();
                        let args: Vec<String> = params.iter().map(|t| self.expr(scope, *t, 2)).collect();
                        let _ = writeln!(out, "{pad}{name}({});", args.join(", "));
                    }
                }
            }
        }
    }

    /// Every value of `scope` as bytes, each as the source sees it: a number as its eight bytes, never as it was given.
    fn shown(&mut self, scope: &[Var], percent: u32) -> String {
        let mut parts = vec!["byte[](0x00)".to_string()];
        for v in scope {
            if self.p(percent) {
                parts.push(match v.ty {
                    Ty::Int => format!("byte[](({}) as byte[8])", v.name),
                    Ty::Bool => format!("byte[](({} as int) as byte[1])", v.name),
                    Ty::Bytes | Ty::Bytes8 | Ty::Byte | Ty::Temporal => format!("byte[](blake2b(byte[]({})))", v.name),
                });
            }
        }
        parts.join(" + ")
    }

    fn contract(&mut self, size: usize) -> (String, Vec<Ty>) {
        let mut functions = String::new();
        for _ in 0..self.rng.gen_range(0..4) {
            let name = self.name("f");
            let params: Vec<Var> = (0..self.rng.gen_range(1..4))
                .map(|_| {
                    let ty = self.any_type();
                    Var { name: self.name("a"), ty, assignable: false }
                })
                .collect();
            let head: Vec<String> = params.iter().map(|p| format!("{} {}", p.ty.name(), p.name)).collect();
            let types: Vec<Ty> = params.iter().map(|p| p.ty).collect();
            let mut scope = params;
            let mut body = String::new();
            let result = match self.rng.gen_range(0..3) {
                0 => None,
                1 => Some(self.any_type()),
                _ => {
                    self.statements(&mut scope, &mut body, 3, 1, "        ");
                    Some(self.any_type())
                }
            };
            match result {
                None => {
                    self.statements(&mut scope, &mut body, 4, 1, "        ");
                    let _ = writeln!(functions, "    function {name}({}) {{\n{body}    }}", head.join(", "));
                }
                Some(ty) => {
                    let e = self.expr(&scope, ty, 3);
                    let _ = writeln!(functions, "    function {name}({}) : {} {{\n{body}        return {e};\n    }}", head.join(", "), ty.name());
                }
            }
            self.functions.push((name, types, result));
        }
        let mut params: Vec<Var> = vec![];
        for _ in 0..self.rng.gen_range(2..7) {
            let ty = self.any_type();
            params.push(Var { name: self.name("p"), ty, assignable: false });
        }
        // A parameter may be assigned, as any variable.
        for p in params.iter_mut() {
            p.assignable = self.p(15);
        }
        let types = params.iter().map(|p| p.ty).collect();
        let head: Vec<String> = params.iter().map(|p| format!("{} {}", p.ty.name(), p.name)).collect();
        let mut scope = vec![
            Var { name: "field".into(), ty: Ty::Int, assignable: false },
            Var { name: "K".into(), ty: Ty::Int, assignable: false },
            Var { name: "MODE".into(), ty: Ty::Int, assignable: false },
        ];
        scope.extend(params);
        let mut body = String::new();
        self.statements(&mut scope, &mut body, size, 3, "        ");
        // Half of them end in what they computed; the rest in nothing, as KPF's scripts do.
        let percent = [0, 40, 100, 100][self.rng.gen_range(0..4)];
        let (result, tail) = if self.p(80) {
            // (Through a variable or not: what a return reads is held by other rules than what a definition reads.)
            let shown = self.shown(&scope, percent);
            let tail = if self.p(50) { format!("        return ({shown});\n") } else { format!("        byte[] out = {shown};\n        return (out);\n") };
            (" : (byte[])", tail)
        } else {
            ("", String::new())
        };
        let source = format!(
            "pragma silverscript ^0.1.0;\ncontract Random(int MODE, int init_field) {{\n    int field = init_field;\n    int constant K = 3;\n    function pair(int pa, bool pb) : (int, bool) {{ int pc = pa * 2; return (pc - 1, !pb); }}\n{functions}    entry run({}){result} {{\n{body}{tail}    }}\n}}\n",
            head.join(", ")
        );
        (source, types)
    }

    fn witness(&mut self, ty: Ty) -> Vec<u8> {
        let hostile = self.p(15);
        match ty {
            Ty::Int | Ty::Temporal => {
                if hostile {
                    const ODD: [&[u8]; 9] = [
                        &[0x80],
                        &[0, 0x80],
                        &[0, 0, 0, 0, 0, 0, 0, 0x80],
                        &[1, 0, 0],
                        &[1, 0, 0, 0, 0, 0, 0, 0, 0],
                        &[0, 0, 0, 0, 0, 0, 0, 0, 0],
                        &[0, 0, 0, 0, 0, 0, 0, 0, 0, 0x80],
                        &[0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x7f],
                        &[0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff],
                    ];
                    return ODD[self.rng.gen_range(0..ODD.len())].to_vec();
                }
                let n: i64 = if self.p(85) { self.rng.gen_range(-6..9) } else { self.rng.gen_range(-400..400) };
                let size = if self.p(80) { None } else { Some(8) };
                kaspa_txscript::serialize_i64(n, size).expect("a number").to_vec()
            }
            Ty::Bool if hostile => [&[2u8][..], &[0x80], &[0], &[1, 0], &[0, 1]][self.rng.gen_range(0..5)].to_vec(),
            Ty::Bool => (if self.p(50) { &[1u8][..] } else { &[] }).to_vec(),
            Ty::Bytes => (0..self.rng.gen_range(0..12)).map(|_| self.rng.gen_range(0..4)).collect(),
            Ty::Bytes8 => {
                let n = if hostile { self.rng.gen_range(0..11) } else { 8 };
                (0..n).map(|i| if i == 0 || self.p(5) { self.rng.r#gen() } else { 0 }).collect()
            }
            Ty::Byte if hostile => vec![0; self.rng.gen_range(0..3)],
            Ty::Byte => vec![self.rng.gen_range(0..4)],
        }
    }
}

#[derive(Default, Debug)]
struct Tally {
    contracts: u64,
    not_compiled: u64,
    refused_when_small: u64,
    refused_when_plain: u64,
    witnesses: u64,
    accepted: u64,
    contracts_accepting: u64,
    plain_bytes: u64,
    small_bytes: u64,
    /// Accepted runs that cost more script units with the size work (no fault: the budget is measured).
    dearer: u64,
    differences: Vec<String>,
}

fn differential(seed: u64, contracts: u64, witnesses: u64) -> Tally {
    let mut t = Tally::default();
    for n in 0..contracts {
        let of = seed.wrapping_mul(1_000_003).wrapping_add(n);
        let mut g = Gen { rng: StdRng::seed_from_u64(of), fresh: 0, functions: vec![] };
        let size = g.rng.gen_range(1..14);
        let (source, types) = g.contract(size);
        let ctor = [g.rng.gen_range(0..3), g.rng.gen_range(-2..200)];
        let (plain, small) = match (compile(&source, &ctor, false), compile(&source, &ctor, true)) {
            (Ok(a), Ok(b)) => (code_and_tag(&a), code_and_tag(&b)),
            (Err(_), Err(_)) => {
                t.not_compiled += 1;
                continue;
            }
            // (A constant the size work brings to light that the compiler refuses: a range past its most, a division by
            // zero in an array of constants.)
            (Ok(_), Err(_)) => {
                t.refused_when_small += 1;
                continue;
            }
            // (And one it refuses in a branch no constant takes, which the size work leaves out.)
            (Err(_), Ok(_)) => {
                t.refused_when_plain += 1;
                continue;
            }
        };
        t.contracts += 1;
        t.plain_bytes += plain.0.len() as u64;
        t.small_bytes += small.0.len() as u64;
        let mut some = false;
        for _ in 0..witnesses {
            let witness: Vec<Vec<u8>> = types.iter().map(|ty| g.witness(*ty)).collect();
            let (a, b) = (run(&plain.0, &plain.1, &witness), run(&small.0, &small.1, &witness));
            t.witnesses += 1;
            t.accepted += a.is_some() as u64;
            some |= a.is_some();
            if let (Some((_, before)), Some((_, after))) = (&a, &b)
                && after > before
            {
                t.dearer += 1;
            }
            if a.as_ref().map(|r| &r.0) != b.as_ref().map(|r| &r.0) {
                t.differences.push(format!("seed {of} ctor {ctor:?} witness {witness:02x?}\nplain {a:02x?}\nsmall {b:02x?}\n{source}"));
                break;
            }
        }
        t.contracts_accepting += some as u64;
    }
    t
}

fn env(name: &str, default: u64) -> u64 {
    std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(default)
}

#[test]
fn random_contracts_do_the_same_with_and_without_the_size_work() {
    let (contracts, witnesses) = (env("SIZE_DIFF_CONTRACTS", 400), env("SIZE_DIFF_WITNESSES", 40));
    let (seed, threads) = (env("SIZE_DIFF_SEED", 1), env("SIZE_DIFF_THREADS", 2));
    let workers: Vec<_> = (0..threads)
        .map(|i| {
            std::thread::Builder::new()
                .stack_size(64 << 20)
                .spawn(move || differential(seed + i, contracts / threads, witnesses))
                .expect("a thread")
        })
        .collect();
    let mut differences = vec![];
    for (i, w) in workers.into_iter().enumerate() {
        let mut t = w.join().expect("a worker");
        differences.append(&mut t.differences);
        println!("{i}: {t:?}");
    }
    differences.sort_by_key(String::len);
    println!("{} differences", differences.len());
    for d in differences.iter().take(env("SIZE_DIFF_SHOW", 3) as usize) {
        println!("----\n{d}");
    }
    assert!(differences.is_empty(), "{} contracts differ", differences.len());
}

/// Whether the plain and the small script of `entry run(<params>) { <body> }` accept a witness (`over` and `two` are there to call).
fn both(params: &str, body: &str, witness: &[&[u8]]) -> (bool, bool) {
    let source = format!(
        "pragma silverscript ^0.1.0;\ncontract Finding(int MODE, int init_field) {{\n    int field = init_field;\n    function over(int n) : int {{ return 10 / n; }}\n    function two(int n) : int {{ return int[2]{{n, 2}}.length; }}\n    entry run({params}) {{ {body} }}\n}}\n"
    );
    let witness: Vec<Vec<u8>> = witness.iter().map(|w| w.to_vec()).collect();
    let verdict = |small: bool| {
        let (code, tag) = code_and_tag(&compile(&source, &[1, 1], small).expect("compiles"));
        run(&code, &tag, &witness).is_some()
    };
    (verdict(false), verdict(true))
}

// The findings: each asserts that the two scripts agree.

const NINE: &[u8] = &[1, 0, 0, 0, 0, 0, 0, 0, 0];

fn agree(params: &str, body: &str, witness: &[&[u8]]) {
    let (plain, small) = both(params, body, witness);
    assert_eq!(plain, small, "plain and small of `{body}` on {witness:02x?}");
}

/// Finding 1, fixed: it was that a byte set to 1 by an if is joined as a number, and where it is not set it is empty.
#[test]
fn a_flag_of_type_byte_is_a_byte() {
    agree("int a", "byte b = 0; if (a > 0) { b = 1; } require(b != byte(0));", &[&[]]);
    agree("int a", "byte b = 0; if (a > 0) { b = 1; } require(b == byte(0));", &[&[]]);
}

/// Finding 2, fixed: it was that `true && b` is b as it was given, 0x02 or 0x80, not the VM's 1 or nothing.
#[test]
fn a_condition_with_true_is_the_vms_own() {
    agree("bool q", "bool c = MODE == 1 && q; require(byte[](c) == byte[](0x02));", &[&[2]]);
    agree("bool q", "bool c = MODE == 1 && q; require(byte[](c) == byte[](0x01));", &[&[2]]);
    agree("bool q", "bool c = MODE == 2 || q; require(byte[](c) == byte[](0x80));", &[&[0x80]]);
}

/// Finding 3, fixed: it was that `x * 0`, `x + 0` and `x * 1` no longer read x, a cast of more than eight bytes.
#[test]
fn arithmetic_that_changes_nothing_still_reads_its_number() {
    agree("byte[] d", "int x = int(byte[8](d)); require(x * 0 == 0);", &[NINE]);
    agree("byte[] d", "int x = int(byte[8](d)); int y = x + 0; require(MODE == 1);", &[NINE]);
    agree("byte[] d", "int x = int(byte[8](d)); int y = 1 * x; require(MODE == 1);", &[NINE]);
    // The arithmetic writes the number in its shortest form, seen through a cast to temporal.
    for body in ["int x = t + 0;", "int x = 0 + t;", "int x = t - 0;", "int x = t * 1;", "int x = 1 * t;", "int x = (t + 1) * 1 - 1;"] {
        let body = format!("{body} require(byte[](temporal(x)) == w);");
        agree("int t, byte[] w", &body, &[&[5, 0], &[5, 0]]);
        agree("int t, byte[] w", &body, &[&[5, 0], &[5]]);
    }
}

/// Finding 4, fixed: it was that a number in an array whose length alone is asked is taken for read, and is not.
#[test]
fn a_parameter_in_an_array_whose_length_is_asked_is_held() {
    agree("int p", "require(int[2]{p + 1, 2}.length == 2);", &[NINE]);
}

/// Finding 5, fixed: it was that MAX and MIN write a temporal again in its shortest form, and its bytes can be seen.
#[test]
fn the_greater_of_two_temporals_keeps_its_bytes() {
    let body = "temporal m = t; if (m < e) { m = e; } require(byte[](m) == w);";
    agree("temporal t, temporal e, byte[] w", body, &[&[5, 0], &[1], &[5, 0]]);
    agree("temporal t, temporal e, byte[] w", body, &[&[5, 0], &[1], &[5]]);
    // An int's form is seen through a cast to temporal.
    for body in [
        "int m = t; if (m < e) { m = e; } require(byte[](temporal(m)) == w);",
        "int m = t; if (m > e + 9) { m = e + 9; } require(byte[](temporal(m)) == w);",
        "int m = t; if (m < 0) { m = 0 - m; } require(e == 1); require(byte[](temporal(m)) == w);",
    ] {
        agree("int t, int e, byte[] w", body, &[&[5, 0], &[1], &[5, 0]]);
        agree("int t, int e, byte[] w", body, &[&[5, 0], &[1], &[5]]);
    }
}

/// Finding 6, fixed: it was that a call, or an argument of one, put in place in an array whose length alone is asked is
/// never computed.
#[test]
fn a_call_in_an_array_whose_length_is_asked_is_made() {
    for witness in [&[][..], &[2]] {
        agree("int a", "require(int[2]{over(a), 2}.length == 2);", &[witness]);
        agree("int a", "require(length(byte[]{over(a) as byte, byte(2)}) == 2);", &[witness]);
        agree("int a", "require(int[2]{over(over(a)), 2}.length == 2);", &[witness]);
        agree("int a", "require(two(10 / a) == 2);", &[witness]);
        agree("int a", "require(two(two(10 / a)) == 2);", &[witness]);
    }
}
