//! `examples/liar.rs`, the test tool that writes false transactions of one's own positions (live run 62), on the world of
//! `origin_cli.rs`, with no node: each kind is written, and the engine answers as expected, either refusing it or taking
//! the lie, which is then answered WRONG or bounded by the commands of the tool.
use super::liar_tool as liar;
use super::*;
use kpf_protocol::cross::SIDE_B;
use kpf_protocol::either::EitherObj;
use kpf_protocol::option_build as ob;
use kpf_protocol::oracle_build::OLive;
use kpf_protocol::thin::Pointed;
use kpf_protocol::thin_build::Payer;
use kpf_protocol::tx::{KeySet, KeyUtxo, MIN_FEE_RATE};

fn sat(f: &str, daa: u64) -> String {
    let mut v = read(f);
    v["daa"] = json!(daa);
    std::fs::write(f, v.to_string()).unwrap();
    f.to_string()
}
/// Runs the program by `key` in the world's own folder: the files it wrote, or why it refused.
fn lie(w: &mut W, key: &str, args: &[&str]) -> Result<Vec<String>, String> {
    let fund = w.h.funding_at(1_000, 30_000);
    w.h.n += 1;
    let od = w.h.p(&format!("lie{}", w.h.n));
    let own = w.h.dir.display().to_string();
    let mut v: Vec<String> = args.iter().map(|x| x.to_string()).collect();
    if !args.contains(&"--own") {
        v.extend(["--own".into(), own]);
    }
    v.extend(["--funder", key, "--funding", &fund, "--out-dir", &od].map(String::from));
    let r = liar::run(&v);
    if r.is_err() {
        assert!(!std::path::Path::new(&od).exists(), "nothing is written where it refuses");
    }
    r.map(|p| p.iter().map(|p| p.display().to_string()).collect())
}
fn tx(p: &[String]) -> Value {
    read(p.iter().find(|f| f.ends_with("-tx.json")).expect("a transaction"))
}
fn says(p: &[String]) -> String {
    tx(p)["engineSays"].to_string()
}
/// The engine takes the statement of the lie, whose file is given back landed at `daa`.
fn stated(p: &[String], daa: u64) -> String {
    assert_eq!(tx(p)["engineTakes"], json!(true), "{}", says(p));
    sat(p.iter().find(|f| f.ends_with("statement.json")).expect("a statement"), daa)
}
/// The engine refuses it by the script at input `at` and for nothing else; it is written with --even-refused alone.
fn refused(w: &mut W, key: &str, args: &[&str], at: usize) -> String {
    let err = lie(w, key, args).unwrap_err();
    assert!(err.contains("the engine refuses it: nothing is written"), "{err}");
    let p = lie(w, key, &[args, &["--even-refused"]].concat()).unwrap();
    let s = says(&p);
    assert!(tx(&p)["engineTakes"] == json!(false) && s.contains(&format!("input {at}: ")), "{s}");
    assert!(!["mass", "fee", "signature operations", "commitment", "Limit", "Exceeded"].iter().any(|x| s.contains(x)), "refused for its script alone: {s}");
    s
}

#[test]
fn liar_a_false_end_is_taken_and_answered_wrong() {
    let mut w = W::new("liar-end", 4);
    let (a, b, c, funder, m1) = (w.a.clone(), w.b.clone(), w.c.clone(), w.funder.clone(), w.m1.clone());
    let lib = l(&w);
    let pos = one_183(&mut w.h, &lib, &m1, &a, &b, &funder, 0);
    let s = w.s("KpfBiState");
    let args = ["false-end", "--position", &pos, "--side", "b", "--price", "10", "--t0", "31000", "--shift", "2", "--script", &s];
    // It writes for testnet-10 alone, for the side whose key pays, and of the run's own keys alone.
    for net in ["mainnet", "testnet-11", "devnet"] {
        assert!(lie(&mut w, &b, &[&args[..], &["--network", net]].concat()).unwrap_err().contains("testnet-10 alone"));
    }
    assert!(lie(&mut w, &a, &args).unwrap_err().contains("not the key of the side"));
    let few = w.h.p("few");
    std::fs::create_dir_all(&few).unwrap();
    std::fs::copy(&b, format!("{few}/b.json")).unwrap();
    assert!(lie(&mut w, &b, &[&args[..], &["--own", &few]].concat()).unwrap_err().contains("names a key that is not in --own"));
    let p = lie(&mut w, &b, &[&args[..], &["--network", "testnet-10"]].concat()).unwrap();
    let text = p.iter().map(|f| std::fs::read_to_string(f).unwrap()).collect::<String>();
    assert!([&a, &b, &c].iter().all(|k| !text.contains(&secret(k))), "no key in a file");
    let st = stated(&p, 31_010);
    let BilateralObj::Statement { on, st: s, .. } = obj(&st) else { panic!("a statement") };
    let paid = |k: [u8; 32]| s.outs.list().iter().filter(|o| o.to == k).map(|o| o.value).sum::<i64>();
    assert_eq!((paid(on.a_key), paid(on.b_key)), (18 * KAS as i64, 22 * KAS as i64));
    // The tool's own commands: disputed at its end, answered WRONG.
    let copy = w.s("KpfStmtDisputeOpen");
    let (d, _) = w.h.build(&a, &["statement", "dispute", "--lib-unchecked", "--registry-unchecked", "--statement", &st, "--point", "0", "--script", &copy]);
    let q = w.h.obj(&d, "disputed-bilateral-statement", 31_020);
    let copy = w.s("KpfBiAnswerClose");
    let (_, out) = w.h.build(&a, &["statement", "answer", "--statement", &q, "--script", &copy]);
    assert!(out.contains("== statement answer") && out.contains("WRONG"), "{out}");
}

#[test]
fn liar_a_forged_root_is_taken_and_the_out_over_it_refused() {
    let mut w = W::new("liar-root", 8);
    let (a, b, c, funder, m1) = (w.a.clone(), w.b.clone(), w.c.clone(), w.funder.clone(), w.m1.clone());
    let lib = l(&w);
    // C, in the middle, long against B and short against A: B and C lie, A is the honest side.
    // (B's margin is above C's in the other position: the out's pot rule asks it, whatever the leg.)
    let p = one_183(&mut w.h, &lib, &m1, &c, &b, &funder, 0);
    let s = w.s("KpfBiDeposit");
    let (d, _) = w.h.build(&b, &["position", "deposit", "--position", &p, "--side", "b", "--amount", "1", "--script", &s, "--lib", &lib.genesis, "--registry", &lib.registry]);
    let p = w.h.obj(&d, "bilateral-position", 30_700);
    let q = one_183(&mut w.h, &lib, &m1, &a, &c, &funder, 1);
    let s = w.s("KpfBiState");
    let leg = ["--leg-byte", "84", "--value", "9"];
    let f = lie(&mut w, &b, &[&["forged-root", "--position", &p, "--side", "b", "--amount", "0.1", "--price", "10", "--t0", "31000", "--script", &s][..], &leg].concat()).unwrap();
    let st = stated(&f, 31_010);
    let copy = w.s("KpfStmtApply");
    let (d, out) = w.h.build(&funder, &["statement", "apply", "--statement", &st, "--script", &copy]);
    assert!(out.contains("the statement writes a state that is no withdrawal of this position"), "{out}");
    let applied = std::fs::read_dir(&d).unwrap().map(|x| x.unwrap().path().display().to_string()).find(|x| x.ends_with("-tx.json")).unwrap();
    let s = w.s("KpfBiOut");
    let args = ["out-forged", "--long", &p, "--short", &q, "--statement", &st, "--applied", &applied, "--applied-daa", "31700", "--script", &s];
    let err = lie(&mut w, &c, &[&args[..], &["--leg-byte", "84", "--value", "7"]].concat()).unwrap_err();
    assert!(err.contains("give the --leg-byte and --value it was made with"), "{err}");
    println!("{}", refused(&mut w, &c, &[&args[..], &leg].concat(), 2));
}

#[test]
fn liar_a_root_that_names_anothers_vault() {
    let mut w = W::new("liar-vault", 8);
    let (a, b, c, funder, m1) = (w.a.clone(), w.b.clone(), w.c.clone(), w.funder.clone(), w.m1.clone());
    let lib = l(&w);
    let s = w.s("KpfBiDepositToken");
    let mut ps = vec![];
    for (k, who) in [&a, &c].into_iter().enumerate() {
        let p = one_183(&mut w.h, &lib, &m1, who, &b, &funder, k);
        let mine = tokens_file(&mut w.h, who, 150);
        let (d, _) = w.h.build(&funder, &["position", "deposit-token", "--position", &p, "--tokens", &mine, "--amount", "100", "--cap", "0.5", "--haircut", "3000", "--depth", "1000", "--key", who, "--key", &b, "--script", &s]);
        ps.push(w.h.obj(&d, "token-position", 30_700));
    }
    let s = w.s("KpfBiStateTokenWithdraw");
    let args = ["vault-root", "--position", &ps[0], "--victim", &ps[1], "--side", "a", "--price", "10", "--token-price", "0.5", "--t0", "31000", "--script", &s];
    // (Refused where the script holds the fix of review A24G, decision 424; without it both are taken.)
    let fixed = include_str!("../../../../contracts/KpfBiStateTokenWithdraw.sil").contains("A24G-1");
    println!("the fix of A24G-1 is in the script: {fixed}");
    for (who, more) in [(&a, &[][..]), (&b, &["--step"][..])] {
        let v = [&args[..], more].concat();
        if fixed {
            println!("{}", refused(&mut w, who, &v, 1));
        } else {
            stated(&lie(&mut w, who, &v).unwrap(), 31_010);
        }
    }
}

#[test]
fn liar_a_false_ask_is_taken_and_cut_where_it_is_applied() {
    let mut w = W::new("liar-ask", 8);
    let (a, funder, m1) = (w.a.clone(), w.funder.clone(), w.m1.clone());
    let (ps, r) = w.facing(&[(&m1, "long", "10", "10", &[])]);
    let s = w.s("KpfBiStateBehind");
    let f = lie(&mut w, &a, &["false-ask", "--position", &ps[0], "--side", "a", "--price", "10", "--t0", "31000", "--asked", "9223372036854775807", "--script", &s]).unwrap();
    let st = stated(&f, 31_010);
    let copy = w.s("KpfStmtApply");
    let (d, _) = w.h.build(&funder, &["statement", "apply", "--statement", &st, "--script", &copy]);
    let note = w.h.obj(&d, "either-note", 31_700);
    assert_eq!(read(&note)["asked"], json!(i64::MAX));
    let copy = w.s("KpfResApplyLeftBilateral");
    let (d, out) = w.h.build(&funder, &["reserve", "apply-note", "--note", &note, "--reserve", &r, "--script", &copy]);
    let BilateralObj::Either(EitherObj::Reserve { r, .. }) = obj(&w.h.obj(&d, "either-reserve", 31_800)) else { panic!("a reserve") };
    assert!(r.called != 0 && r.owed > 0 && r.owed < i64::MAX / 2, "called, and its debt is a number that can be paid: {out}");
}

#[test]
fn liar_the_second_step_of_back_before_its_time_is_refused() {
    let mut w = W::new("liar-back", 4);
    let (a, funder, m1) = (w.a.clone(), w.funder.clone(), w.m1.clone());
    let (_, r) = w.facing(&[(&m1, "long", "10", "10", &[])]);
    let s = w.s("KpfResWithdrawBilateral");
    let err = lie(&mut w, &funder, &["back-early", "--reserve", &r, "--daa", "32000", "--script", &s]).unwrap_err();
    assert!(err.contains("the first step"), "{err}");
    let called = a24f::reserve_as(&w, &r, "called", |r| r.called = 31_000);
    let err = lie(&mut w, &funder, &["back-early", "--reserve", &called, "--daa", "39000", "--script", &s]).unwrap_err();
    assert!(err.contains("the wait was over"), "{err}");
    let says = refused(&mut w, &a, &["back-early", "--reserve", &called, "--daa", "32000", "--script", &s], 1);
    assert!(says.contains("LockTime"), "for the wait and nothing else: {says}");
}

#[test]
fn liar_the_files_key_sign_refuses() {
    let mut w = W::new("liar-sign", 4);
    let (a, b, funder, m1) = (w.a.clone(), w.b.clone(), w.funder.clone(), w.m1.clone());
    let lib = l(&w);
    let pos = one_183(&mut w.h, &lib, &m1, &a, &b, &funder, 0);
    let (offer, state, od) = (w.s("KpfOfferPlaceBilateral"), w.s("KpfBiState"), w.h.p("signed"));
    let f = lie(&mut w, &b, &["partial-offer", "--position", &pos, "--side", "a", "--price", "0", "--daa", "31000", "--anchor", &lib.anchors[2], "--script", &offer]).unwrap();
    let (ok, _, err) = w.sign(&f[0], &a, &od, &["--price", "0"]);
    assert!(!ok && err.contains("it spends no position"), "{err}");
    let f = lie(&mut w, &b, &["partial-close", "--position", &pos, "--side", "a", "--price", "8.6", "--t0", "31000", "--script", &state]).unwrap();
    let (ok, _, err) = w.sign(&f[0], &a, &od, &["--price", "0"]);
    assert!(!ok && err.contains("your key would sign inside KpfBiStateClose"), "{err}");
    let text = std::fs::read_to_string(&f[0]).unwrap();
    assert!(!text.contains(&secret(&a)) && !text.contains(&secret(&b)));
}

/// The numbers found, run at the engine: the holder states the writer's whole liquidation, it is disputed at its end,
/// and answered RIGHT beside `KpfBiRiskOptionAll`; the other verdict is refused.
#[test]
fn liar_the_numbers_of_the_search_that_tries_all() {
    let w = W::new("liar-all", 4);
    let sf = w.h.p("series.json");
    w.h.ok(&["series", "create", "--market", &w.m1, "--kind", "call", "--strike", "10", "--next-day", "600000", "--out", &sf]);
    let env = w.h.p("all.env");
    liar::run(&["option-all", "--series", &sf, "--out", &env].map(String::from)).unwrap();
    let said = std::fs::read_to_string(&env).unwrap();
    println!("{said}");
    let of = |k: &str| kpf_cli::args::kas(said.lines().find_map(|l| l.strip_prefix(k)).unwrap()).unwrap();
    let s = kpf_cli::series_cmds::series_from(&sf).unwrap();
    // (A unit is of the scale 10^8, as a KAS is of sompi.)
    let n = liar::AllNumbers { units: of("UNITS="), premium: of("PREMIUM="), hold: of("HOLD="), write: of("WRITE="), price: of("PRICE=") };
    let t0 = (s.day - 30_000) / 100 * 100;
    let x = liar::all_position(&s, &n, public(&w.a), public(&w.b), t0 - 1_000).unwrap();
    let g: Value = read(&w.lib.genesis);
    let g = kpf_protocol::tx::tx_from_rpc_json(&g["transaction"]).unwrap();
    let lib = kpf_protocol::bilateral_build::bilateral_lib_check(&g).unwrap();
    let scripts = kpf_protocol::either_build::either_lib_scripts(&g, t0 as u64 - 2_000);
    let script = |n: &str| kpf_protocol::split::any(&scripts, n).unwrap();
    let mut keys = KeySet::new();
    for k in [&w.a, &w.b, &w.c] {
        keys.add_secret(&kpf_cli::keys::load(std::path::Path::new(k)).unwrap().secret).unwrap();
    }
    let op = |b: u8| TransactionOutpoint { transaction_id: TransactionId::from_bytes([b; 32]), index: 0 };
    let coin = |b: u8, k: &str| [KeyUtxo { outpoint: op(b), amount: 1_000 * KAS, daa: t0 as u64 - 2_000, key: public(k) }];
    let id = Some(Hash::from_bytes([0x52; 32]));
    let held = x.pot();
    let st = x.liq_or_step(SIDE_B, &[n.price], t0, held).unwrap().unwrap();
    assert!(st.after.is_none(), "the whole of it");
    let pos = OLive { s: x.clone(), value: held as u64, id, op: op(0x61), daa: t0 as u64 - 1_000 };
    let f = coin(0x62, &w.a);
    let b = ob::option_stated(&lib, &pos, &script("KpfBiStateOption"), &st, Payer { funds: &f, change_to: public(&w.a), rate: MIN_FEE_RATE }).unwrap();
    let taken = |b: &kpf_protocol::oracle_build::OBuilt| {
        let sg = b.sign(&keys).unwrap();
        kpf_protocol::verify::verify(&sg.tx, &sg.entries).is_ok()
    };
    assert!(taken(&b), "stated");
    let on = x.bound_by(st.st.kind, SIDE_B, t0, &st.st.stater_key);
    let q = OLive { s: Pointed { st: st.st, disputer: public(&w.c), point: 0 }, value: (st.st.held + 2 * st.st.bond) as u64, id, op: op(0x63), daa: t0 as u64 + 20 };
    for (force, want) in [(None, true), (Some(false), false)] {
        let f = coin(0x64, &w.a);
        let (b, right) = ob::option_answer_end(&lib, &q, &on, &st.tk, &script("KpfBiAnswerCloseOption"), &script("KpfBiRiskOption"), public(&w.a), Payer { funds: &f, change_to: public(&w.a), rate: MIN_FEE_RATE }, force, None).unwrap();
        let all = kpf_protocol::bilateral_build::bilateral_script_spk("KpfBiRiskOptionAll").unwrap();
        assert!(b.tx.outputs.iter().any(|o| o.script_public_key == all), "beside the script that tries every cut");
        assert_eq!((taken(&b), right), (want, want));
    }
}

#[test]
fn liar_prints_no_hex() {
    let k = "ab".repeat(32);
    let s = liar::san(&format!("a {k} b:{k}{k}, kaspatest:qq{k} end {}", &k[..63]));
    assert!(!s.contains(&k) && !s.contains("kaspatest") && s.contains(&k[..63]) && s.ends_with(&k[..63]), "{s}");
}
