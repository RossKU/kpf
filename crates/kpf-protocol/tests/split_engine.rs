//! The library with one script a call (docs/DESIGN-SPLIT.md): what holds of every script of it, and of the one entry the
//! split adds that names no object (`KpfOrderMatchBehind.stand`), at the engine. That every part refuses what the other
//! parts of its source take is held of every accepted transaction of 22 suites (`OBuilt::refused_by_other_parts`); that
//! the search shown is the search tried, in `auditO2_merge.rs`.

use kaspa_consensus_core::tx::{CovenantBinding, Transaction, TransactionInput, TransactionOutpoint, TransactionOutput, UtxoEntry};
use kaspa_consensus_core::Hash;
use kpf_protocol::bilateral_build as tb;
use kpf_protocol::split::{self, PARTS};
use kpf_protocol::state::sm8;
use kpf_protocol::tx::push_data;
use silverscript_abi::ArtifactValue;

const LIB: [u8; 32] = [0x6c; 32];
const OID: [u8; 32] = [0x0b; 32];
const KAS: u64 = 100_000_000;

fn abi(name: &str) -> &'static silverscript_abi::SilAbiArtifact {
    kpf_protocol::thin_artifacts::base(name).unwrap_or_else(|| panic!("{name}: no artifact"))
}

/// A copy of `name` spent by the signature script `sig` (its script pushed after it) and written again with the fee, and,
/// where one is given, an object spent beside it by `go(0, 0)`: whether each input passes. The copy stood 40 DAA, as
/// `stand` asks (decision 276 of docs/DESIGN-SPLIT.md).
fn spent(name: &str, sig: &[u8], object: bool) -> Vec<bool> {
    let code = tb::code_of(name).expect("a script of the library").to_vec();
    let spk = kaspa_txscript::pay_to_script_hash_script(&code);
    let lib = Hash::from_bytes(LIB);
    let op = |n: u32| TransactionOutpoint { transaction_id: Hash::from_bytes([7; 32]), index: n };
    let mut inputs = vec![TransactionInput::new_with_compute_budget(op(0), [sig, &push_data(&code)].concat(), 0, 0)];
    let mut entries = vec![UtxoEntry::new(9 * KAS, spk.clone(), 100, false, Some(lib))];
    let outputs = vec![TransactionOutput { value: 9 * KAS + 200_000, script_public_key: spk, covenant: Some(CovenantBinding { authorizing_input: 0, covenant_id: lib }) }];
    if object {
        let redeem = kpf_protocol::thin_artifacts::kit().object(&LIB, &[0x33; 32]);
        let go = silverscript_abi::encode_contract_entry_sig_script(abi("KpfObject"), "KpfObject", "go", &[ArtifactValue::Int(0), ArtifactValue::Int(0)]).expect("encoded");
        inputs.push(TransactionInput::new_with_compute_budget(op(1), [go, push_data(&redeem)].concat(), 0, 0));
        entries.push(UtxoEntry::new(5 * KAS, kaspa_txscript::pay_to_script_hash_script(&redeem), 100, false, Some(Hash::from_bytes(OID))));
    }
    let tx = Transaction::new(1, inputs, outputs, 140, kaspa_consensus_core::subnets::SUBNETWORK_ID_NATIVE, 0, vec![]);
    kpf_protocol::verify::run_inputs(&tx, &entries, kpf_protocol::verify::Meter::Unlimited).iter().map(|r| r.is_ok()).collect()
}

/// `stand` writes its copy again and lets nothing else go: no object opens beside it, whatever stands in its signature
/// script. Its one argument is the number nothing; the 24 bytes of three places in its stead, or pushed before it with an
/// age after them as an operation's are (which the object beside it reads as naming it), fail the copy's own input.
#[test]
fn a_copy_that_stands_names_no_object() {
    let name = "KpfOrderMatchBehind";
    for name in [name, "KpfOrderMatchWrittenOption"] {
        let a = abi(name);
        let contract = a.contracts.keys().next().expect("one contract");
        let call = |n: i64| silverscript_abi::encode_contract_entry_sig_script(a, contract, "stand", &[ArtifactValue::Int(n)]).expect("encoded");
        let sig = call(0);
        assert_eq!(spent(name, &sig, false), [true], "{name}: a copy stands and goes on");
        assert_eq!(spent(name, &call(1), false), [false], "{name}: another number");
        assert_eq!(spent(name, &sig, true), [true, false], "{name}: an object beside it is not opened by it");
        // (The object names input 0 and place 0; it is input 1.)
        let who = [push_data(&[sm8(1), sm8(1), sm8(1)].concat()), push_data(&sm8(0))].concat();
        let number = sig.iter().position(|b| *b != 0).expect("the tag's push");
        let tag = &sig[number..];
        assert_eq!(spent(name, &[&who[..], &sig].concat(), true), [false, true], "{name}: three places pushed before its number: the object would open, and the copy is refused");
        assert_eq!(spent(name, &[&who[..], tag].concat(), true), [false, true], "{name}: three places and an age in place of its number: the same");
        assert_eq!(spent(name, &[&push_data(&[sm8(1), sm8(1), sm8(1)].concat())[..], tag].concat(), false), [false], "{name}: 24 bytes are no number");
    }
}

/// Every script of the library begins as `KpfLibCopy` asks of what it copies, has an entry `release` where the collectors
/// sweep it, and is one the readers name: each part by its source, with its source's entry and arguments; and no two
/// scripts are the same bytes.
#[test]
fn every_script_of_the_library() {
    let names = tb::bilateral_lib_names();
    let mut codes = std::collections::BTreeMap::new();
    for name in &names {
        let code = tb::code_of(name).expect("pinned");
        assert_eq!(&code[..10], &[0x6b, 0x08, 1, 0, 0, 0, 0, 0, 0, 0], "{name} begins as KpfLibCopy asks");
        assert!(codes.insert(code.to_vec(), *name).is_none(), "{name} has another script's bytes");
        let entries = &abi(name).contracts.values().next().expect("one contract").entries;
        if !kpf_protocol::thin_artifacts::COLLECTORS.contains(name) {
            assert!(entries.contains_key("release"), "{name} has no `release`");
        }
    }
    for p in PARTS {
        assert!(names.contains(&p.name) && !names.contains(&p.source), "{}", p.name);
        assert_eq!(split::whole_of(p.name), p.source);
        let of = |n: &str| abi(n).contracts.values().next().expect("one contract").entries.iter().filter(|(e, _)| e.as_str() != "release").map(|(e, x)| (e.clone(), x.dispatch_tag.as_bytes().to_vec(), x.params.iter().map(|q| q.name.clone()).collect::<Vec<_>>())).collect::<Vec<_>>();
        if p.case.is_some() || p.entries.is_empty() {
            let first = PARTS.iter().find(|q| q.source == p.source).expect("itself at the least");
            // (Of the firm end the terms' bytes differ by the book, so its tag does.)
            let named = |n: &str| of(n).into_iter().map(|(e, tag, args)| (e, tag.into_iter().filter(|_| p.case.is_some()).collect::<Vec<u8>>(), args)).collect::<Vec<_>>();
            assert_eq!(named(p.name), named(first.name), "{}: the entries and arguments of its source", p.name);
        } else {
            assert_eq!(of(p.name).iter().map(|(e, _, _)| e.as_str()).collect::<std::collections::BTreeSet<_>>(), p.entries.iter().copied().collect(), "{}", p.name);
        }
    }
    let manifest: serde_json::Value = serde_json::from_str(split::manifest_text()).expect("the manifest");
    for name in split::names() {
        assert_eq!(manifest["contracts"][name]["script_len"].as_u64(), Some(tb::code_of(name).expect("pinned").len() as u64), "{name}: its length in the manifest");
    }
    println!("{} scripts, {} bytes in all", names.len(), codes.keys().map(|c| c.len()).sum::<usize>());
}
