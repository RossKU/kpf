//! The oracle-market builders (`kpf_protocol::oracle_build`) on the pinned artifacts: every transaction shape of a
//! market's life, signed, metered and balanced, passes `verify::verify` (the engine with consensus metering, the fee
//! floor, outputs not above inputs, the storage-mass commitment, the block limits); the pinned manifest and checksums
//! agree with the sources; the codecs invert each other; and fixed TEST-ONLY keys and inputs give fixed transactions
//! (golden vectors: transaction id and the SHA-256 of the RPC JSON). If a contract or a builder rule changes on purpose,
//! run with `KPF_GOLDEN=print` and update `GOLDEN`.

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kpf_protocol::bond::{Bond, RING};
use kpf_protocol::judge::{Js, YES};
use kpf_protocol::oracle::*;
use kpf_protocol::oracle_artifacts as pinned;
use kpf_protocol::oracle_build::*;
use kpf_protocol::state::{KIND_CLOSE, KIND_LIQ, LONG, SHORT};
use kpf_protocol::tx::{p2pk_spk, pubkey_of, rpc_json, KeySet, KeyUtxo, MIN_FEE_RATE};
use sha2::{Digest, Sha256};

const KAS: u64 = 100_000_000;

fn sha(b: &[u8]) -> String {
    Sha256::digest(b).iter().map(|x| format!("{x:02x}")).collect()
}

fn contracts() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../contracts")
}

#[test]
fn the_oracle_manifest_and_checksums_agree_with_the_sources() {
    let m = pinned::manifest();
    assert_eq!(m.format, "kpf-artifacts/oracle-1");
    for (name, text) in pinned::artifact_texts() {
        let c = &m.contracts[name];
        let src = std::fs::read_to_string(contracts().join(format!("{name}.sil"))).unwrap().replace("\r\n", "\n");
        assert_eq!(c.source_sha256, sha(src.as_bytes()), "contracts/{name}.sil changed: regenerate the artifacts");
        assert_eq!(c.artifact_sha256, sha(text.replace("\r\n", "\n").as_bytes()), "{name}");
    }
    let sums = std::fs::read_to_string(contracts().join("artifacts/oracle/SHA256SUMS")).unwrap();
    let mut seen = 0;
    for line in sums.lines() {
        let (h, path) = line.split_once("  ").unwrap();
        let text = std::fs::read_to_string(contracts().join(path)).unwrap().replace("\r\n", "\n");
        assert_eq!(h, sha(text.as_bytes()), "{path}");
        seen += 1;
    }
    assert_eq!(seen, 11, "five sources, five artifacts, the manifest");
    let k = pinned::kit();
    for t in [&k.open, &k.pair, &k.pending, &k.bond, &k.stake] {
        let c = &m.contracts[t.name];
        assert_eq!((t.prefix.len(), t.suffix.len(), t.state_len), (c.prefix_len, c.suffix_len, c.state_len), "{}", t.name);
        assert_eq!(t.hash.iter().map(|b| format!("{b:02x}")).collect::<String>(), c.template_hash);
    }
    assert_eq!((k.open.state_len, k.pair.state_len, k.pending.state_len), (OPEN_STATE_LEN, PAIR_STATE_LEN, PENDING_STATE_LEN));
    // The slot and the judge are the templates of slices A and B1, byte for byte (their tests compile them from source).
    assert_eq!((k.bond.state_len, k.stake.state_len), (kpf_protocol::bond::BOND_STATE_LEN, kpf_protocol::judge::STATE_LEN));
}

#[test]
fn the_codecs_invert_each_other_and_decode_by_template() {
    let m = samples::market();
    assert!(m.check().is_ok());
    assert_eq!(OMarket::decode(&m.bytes()).unwrap(), m);
    let p = samples::pair(&m);
    let w = samples::pending(&p);
    let o = samples::order(&m, LONG, [9; 32]);
    let b = Bond::new([7; 32], m.bond_market(), 3);
    let s = Js::free([7; 32], m.judge_market());
    for obj in [OObj::Pair(p), OObj::Pending(w), OObj::Order(o), OObj::Slot(b), OObj::Stake(s)] {
        assert_eq!(OObj::decode(&obj.redeem()).unwrap(), obj, "{}", obj.kind());
    }
    // The feed definition's hash is the block's; one byte changed is another market.
    assert_eq!(m.feed_hash, feed_hash_of(samples::FEED.as_bytes()));
    let mut m2 = m;
    m2.feed_hash = feed_hash_of(samples::FEED.replace("10 seconds", "11 seconds").as_bytes());
    assert_ne!(m.id(), m2.id());
    // Golden: the sample market's id and block.
    let golden_id = "see GOLDEN_MARKET";
    let id_hex: String = m.id().iter().map(|b| format!("{b:02x}")).collect();
    if std::env::var("KPF_GOLDEN").as_deref() == Ok("print") {
        println!("GOLDEN_MARKET = {id_hex} (block sha256 {})", sha(&m.bytes()));
    } else {
        assert_eq!(id_hex, GOLDEN_MARKET, "{golden_id}");
    }
}

const GOLDEN_MARKET: &str = "c013abefdf957173738632bba915c0d16b4b034560f2d7e90b1dd7fecc35ad5d";

const GOLDEN: &[(&str, &str, &str)] = &[
    ("create slot", "0247f315127f05f1cf50155909aaf038f45f4d3cc920c1a5f5638737d89ec0d2", "29b7328c3f7f8c2c46420bc6347559cc6458ff3dde27d9da3c0a26be5fcc7ae5"),
    ("create stake", "b628730c7b5fe34034997d66de5d59f7ef1c6ffe47fe34c7959e4ac925d2819e", "c31600b83e03ad862f1d9c8cba7c2244583948a5aea5f4b0770cd2774d3b717f"),
    ("create the underwriter's stake", "fbc1656b757de893543d179ce20f51b87c96ff42fb67555c40049aacad4adb43", "ba1a4236cef3aad8acfef1b77825c45342181887d1599f990902c6eddd5cf547"),
    ("create long order", "5ce74d9048b7a72e0eb34c56c81445659370b4e1e8c254e624ae232d5eca3e0b", "9c7cf9839b5fbda6237240b57aaa1c337cb10fce12bb860cbb4ca928563a73de"),
    ("create short order", "5eb0671f94520d36a1980a8c08da82f86cd5a5b4bd71bff55e4c746851ec16c5", "979704ac976d2aff234592bc43710298bd4e10ffdc8fe5d63e5d5f49df0806ad"),
    ("open pair A", "6e792e2a0cfc6a8e8fbd2fc85eb273565f5179ef11282e4a8da9da9695fdcf6d", "63016e988bdeb51ccd3dec3e43db59faaf1f992ac21a4b65b4e50f61cd9b6bd2"),
    ("open pair B", "353c0e9992701046369668ad6200497909173ea5965eda4776416e89257de39a", "f68ff80c928aede7a8dfb43ab011cd47723d0782b24076d404693228366a1784"),
    ("propose a liquidation", "260438a1ce7db703e2d9f85e96c92d9621c2911337cec38b6f11508a8e260397", "de2a9ad7f44a44cf1c5a8a8cb8dc05d22956ede70f06c5bbc193da27f4cdc6e3"),
    ("contest", "726f8661a70b847fe367728e939a0a6845a0bb1a4481912eb260bc27608cdb78", "85a942db8ab0e52cca59a5bf84cd2bc28ac217daa1d40276759256bffac6169e"),
    ("resolve and decide (refuted)", "967dfa9932fb680278fa3d365a98a0dc59901952f645a3df3864e312df8d7dff", "0bf21eb0ed7c236376c1d78900df43414d93ff7db4fb15657133ee20c9e4ba4f"),
    ("finalize refuted (restore)", "8850611b0d53f1c19c1f1976be763ccffd71521dee6b16fabfd794528ed4b857", "898e0a8ca004e0df927f9acf5d3db7bf0e0ba75348c6c8574e9e21f5e40d9447"),
    ("settle the opener's receipt", "ab0eae397894f7309dbd678c9d0cc66360c0a413599478dfb20e250b42da02d4", "219191d7bbc7a8f00a82bf56cd88fef023ae50d01cf6e5ecddb3ac11a6ffa120"),
    ("close the pool", "d88bf4ec997d5a0414e406b75ccdee1c512f9cbe6782db5ee02ef0e38028b015", "7a82730c1b1363b3af8f3683b224a3f2e21a2dca827cdb961343bf03df924268"),
    ("propose again", "8a342e64442db6ebd58afce770322116eff951d04c19ea1559494d5a6e38e7a6", "9a63511a370004c28dffe78f96b086d9ccd075d547165c549261bc58a1f7ccf9"),
    ("create a second stake", "c624a2f5c089e26bbda02ff73dfc828eb1ccce1b324a0b8dc69ebb5489be276d", "32c9adb5fa5e995b98975ac56560e7d4a81cba5d2befdf924388c1174e37763d"),
    ("contest a true claim", "f99feebadb576165f54193fca2d875d8ea4246aabd82bfc8324e0c1f81709763", "1b833ee19797d59b7c14d3253a8a72a5a3130219aec179bc9517a69fc65d8e17"),
    ("deposit the defence", "7537852ec977137ebae96df3df21a9c856fd9cb4190d548f3447ad519bc5c388", "ea1983d3870b54f0437833839b73eb50cb53e8bd032c3dda262f96b04f279597"),
    ("resolve and decide (upheld)", "60c99b751675d5adb815b1759cc9c8cd7c06bed5ed222683e5de4011d81e28dd", "52e9400e040139fbc86816a65e9dc93976e869a8adc6d1e0fba879631e569512"),
    ("finalize upheld (forfeit)", "5edf2eea5397038346eaadd0b23151ac2a641b184c992de48b11bc409c1f0620", "93695ca516478de5c14691c48cef5a70d874aa5b6b9b72cede9634b23e1b6cca"),
    ("settle a winning and a losing receipt", "a22686681dc0f44d07ffbc40faf490422a1a8240ba36e6b1bffda13bbdb9f423", "fd6cde0ded82ad275a4b024bdfad9f030168d2d0f88005c61adfe2a9c7496edd"),
    ("close the pool with a burn", "59f1aeb1b4566b14c18622f85efabfa6c30bf204d31a4c5a256936a9b19eae42", "f6123c19fb45b4957c49ec6e5d447465e327c494e5ea684c3cdbd55709fe8942"),
    ("propose on B", "0d3350e79011bf630cf28c76a1a949fd615b98085724b4e820ccce15320e2c2c", "90ac6baadb1d0d845d859ac9cf557d79f8e0606b0227e9fac368c192b48adebd"),
    ("cure", "414a53505efbae502a1c3b22a6d53ecafbdb38d552ff196ea1984064b5e3170d", "9a51edd0ca3d9b499654f6d72fa6637603d1415d15256a022c70e84491056826"),
    ("renew B", "f75b38e5dec29bdcd8c213b9f839e46e4828a8a8cd7b2b20c27c8552567ae704", "be7d4e81f7163770ef6057df8f5e18590ebcd6e15816ed715bbadee8c262463d"),
    ("amend: list the long", "69225311003185ee59e739f8d9889d3dfdb6604613f39751874678617feead75", "8708543864a11d330825a9070a5ab60c1195b21ecbecdf235039360330d82c5b"),
    ("transfer the long to a signing taker", "0d788e060764150270dbc79ccfb1a347c66b1b3f464bc0f29d732560be0fbc9c", "bc0daff7fee6c779099ccc0d28449ee3338dff97ae86a40839650d7a1642377a"),
    ("amend: the taker lists", "882226708dc2ee87a86a31a8cf3a79b26da000f929839c4f8e7845e881419d2d", "c46f90b2f981a0638bd4076287f932897d2c30771c1ce858ccc84b5292185e7a"),
    ("amend: the short lists", "764c15c5f9e63b7d6411ae0999f628bbb19e5515ddea393284638c6bee7106b9", "caa17c585d6302f3030a7f48dca57de386c40bc75a486eca5ddffd0bff13c401"),
    ("mutual close", "7f8fd4b6e622d059e1c6a58f8d7e626df43a1bf991023183a0d5c0456a70619e", "fc4245f614ec22bde7cd91e6ca5d414fb8f04a77d9f8c23ae8d3d9961b9fef36"),
    ("lapse settle", "42d61388eca24f3e44943e3d20550652706b6944a5aa70abb6e00241c1aa8666", "3c3af9ab276bca9185b98d82c47ff1390f9bb2dcd34636478f685a2761d42c03"),
    ("create long order 3", "d600a5a58155c2b0631b88d8ff5ba6ae1f7e84a27bf6b0eca5607223c48af3c5", "bf4dd26855ae658f80cd1de9c285319febb04f03b55023a787e761de8f4fc621"),
    ("create short order 3", "3abd672395797a14f40fdf52071dc7dffd57c871d7341018be1ee24cd8d9bc55", "ee047e5796747f13c4ec0073dcfa337c374b86a1787c1a26b745ab62a7534353"),
    ("open pair C", "9286b6e46a1ee31897bd50d4d0b82c0899536209420f724b07b3d7fde285f7bf", "eae41bd80c7939c9e42bd6dca2a8bc2c0caa2e9ebf147f35dd094feea9e6169c"),
    ("cooperative close", "0503a5d9f7da16f4e1162d085a1a2bdec3f82c424b3923ae405de1122f454aa8", "d7287d7b640d5f99d41c4da3dff9932e7109ff444da539219113ba8ecf76e768"),
    ("advance the slot", "f93ef2a883de14166dbffebca5352817a4b8a18ed6e85537b24f7daf70b7f7c9", "df0fa21cdddd5dfafb08334978c41ca9678a7856ed8755673a750df6698b9a49"),
    ("split the slot", "59d1fedade7dca76d03dadea8388c3ffaad55eb3eb0d0ade5547f127f5ce0444", "6227fed44a7448ee55f8665710e147083b65d07cd0a0b1d4fbb522534c39090a"),
    ("unbond child A", "21c38aa995fc017877333b5055bcceeb7b1d90d7f5d3d30357eccadcbb735962", "f09acb38654b9f23570b09e465071ad7620e545634dcd0dbafb78dbfa50fddca"),
    ("withdraw child A", "efae78802be5889f257ed6ef29ed541f18d6d8512e751b54b23ba9892ae62d75", "366f4a4a86ea278b07ed9288f3cccd101788ff0f1d0d658c85e17831ca3feabf"),
    ("unbond a stake", "397a5210de0b1ec8def7d9ef977a4d7827867fd5795984e02252c7f9723b4e68", "c96d9fbd7e1edaafb8d328a8e5fe4bd4faca056f5bf06c608de5e50dd3f061c8"),
    ("withdraw a stake", "facc6bd5df9973fc927909d4c28d2a9cf6e1223d11c0a04c5cfba9a45ad0acda", "40c0ca336322495bdbb8b895c0f6fb20c733a9cd00d5c3feec3409b1de964450"),
    ("create long order 4", "377d78e3dd2fb94a31692203219851e82bd762c4a3d38f47fa0267dd1bb9466a", "93c7d11f1124ebe793f9992580ce0dca54e7bc3b2d39f97b1e0027a75759e8cb"),
    ("create short order 4", "8bb787540869ff05e825045304df32522952cc7223abd47134b30a3d88323ab0", "1a3ccf7574b9c6987cacde5a14edb22a13919ed9e94d82bc5ab7a747d5ece3e5"),
    ("create a second slot", "f00cd5cc46e41c529e86d86be83272a78de3be81ccd8b04439bfbe61bcd3920f", "8d55b47bcd4b6af6b4a68c06cda0570f2f6d92d6618ca4f77e5a391bda32ecaa"),
    ("open pair D", "4c3caa635d7213b359c2c38e75ddcd4120ec9820c7102a1f04c34eb9f27ba496", "05c8a43b8e7941fac62634fa1f7be1e4a8f6c0edb197d02cf8df804623e7d4d4"),
    ("propose a close", "a6497d44a67a52460800083df60ee5f2bb1c3f1513dda9727805feb44ea46342", "6ea5291827a844300cc2dc444c9628bf1a52372f526e6369b0f6e3f1630303f0"),
    ("finalize the close", "3a05ce95050880c6f6f8e3dbc203d6c973b285dfb5b8f267d936cfc224a74d74", "f1f06f50c48f9cea6b22229777ff15a251f81cd4e2e60a14f597b650f0075f16"),
];

struct Chain {
    n: u32,
    rows: Vec<(String, String, String)>,
    keys: KeySet,
}

impl Chain {
    fn mint(&mut self, key: [u8; 32], kas: u64, daa: u64) -> KeyUtxo {
        self.n += 1;
        let mut b = [0x7au8; 32];
        b[..4].copy_from_slice(&self.n.to_le_bytes());
        KeyUtxo { outpoint: TransactionOutpoint { transaction_id: TransactionId::from_bytes(b), index: 0 }, amount: kas * KAS, daa, key }
    }
    fn sign(&mut self, name: &str, b: &OBuilt) -> OSigned {
        let sg = b.sign(&self.keys).unwrap_or_else(|e| panic!("{name}: {e}"));
        let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
        assert!(v.is_ok(), "{name}: {:?}", v.errors());
        self.rows.push((name.into(), sg.tx.id().to_string(), sha(serde_json::to_string(&rpc_json(&sg.tx)).unwrap().as_bytes())));
        sg
    }
}

/// The object `s` created at output index `i`.
fn nth<T>(sg: &OSigned, i: usize, s: T, daa: u64) -> OLive<T> {
    let o = &sg.tx.outputs[i];
    OLive { s, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: i as u32 }, daa }
}

/// Defect 1 of the first live run: the vouch input is the underwriter's own plain UTXO; `KpfPairO.propose` checks only
/// that it is a P2PK input of the underwriter with a SIGHASH_ALL signature, never where its value goes. What is left of
/// it must reach the underwriter in an explicit output (never the funder's change), and the underwriter's signature
/// must cover that output: redirecting it breaks the vouch input. A liquidation's proposer is the underwriter: the
/// vouch input funds everything the claim adds to the contract outputs, `adds` = pending part + remainder - the pair
/// (the bond, and the carrier of the new part when n < s; live run 1 found the funder paying that carrier while a
/// cure refunded it to the underwriter). The owner gets `value - adds`, no output if that is zero, and the funder only
/// pays the fee. A close's bond is the closer's (the owner gets the whole value back).
fn assert_vouch_returned(sg: &OSigned, vouch: &KeyUtxo, funder: &[u8; 32], is_close: bool, adds: i64) {
    let back = if is_close { vouch.amount } else { vouch.amount - adds as u64 };
    let closer_signs = is_close;
    let to_owner: Vec<usize> = (0..sg.tx.outputs.len()).filter(|&i| sg.tx.outputs[i].script_public_key == p2pk_spk(&vouch.key)).collect();
    assert_eq!(to_owner.len(), 1, "exactly one output goes to the underwriter: {:?}", sg.output_labels);
    assert_eq!(sg.tx.outputs[to_owner[0]].value, back, "the underwriter gets exactly {back}: {:?}", sg.output_labels);
    // What the claim adds is inside the contract outputs: they hold the pair's value plus `adds`.
    let ins_contract = sg.entries[0].amount as i64;
    let outs_contract: i64 = sg.output_labels.iter().zip(&sg.tx.outputs).filter(|(l, _)| *l == "pending part" || *l == "remainder").map(|(_, o)| o.value as i64).sum();
    assert_eq!(outs_contract, ins_contract + adds, "the pending part and the remainder hold the pair's value plus {adds}");
    if !is_close {
        // The funder pays only the fee: its change is its input less the fee.
        let fin: i64 = sg.entries.iter().enumerate().filter(|(i, _)| sg.input_labels[*i] != "pair" && !sg.input_labels[*i].contains("vouch")).map(|(_, e)| e.amount as i64).sum();
        let fout: i64 = sg.tx.outputs.iter().filter(|o| o.script_public_key == p2pk_spk(funder)).map(|o| o.value as i64).sum();
        let total_in: i64 = sg.entries.iter().map(|e| e.amount as i64).sum();
        let total_out: i64 = sg.tx.outputs.iter().map(|o| o.value as i64).sum();
        assert_eq!(fin - fout, total_in - total_out, "the funder pays exactly the network fee");
    }
    let j = sg.input_labels.iter().position(|l| l.contains("vouch")).expect("a vouch input");
    assert_eq!(sg.entries[j].amount, vouch.amount);
    // SIGHASH_ALL: one 65-byte signature, 0x01 last (the contract's `vouched` requires exactly this).
    let ss = &sg.tx.inputs[j].signature_script;
    assert!(ss.len() == 66 && ss[0] == 0x41 && ss[65] == 0x01, "the vouch signature is SIGHASH_ALL");
    // The funder's change is a different output.
    let change = sg.output_labels.iter().position(|l| l == "change").expect("change");
    assert_ne!(change, to_owner[0]);
    assert_eq!(sg.tx.outputs[change].script_public_key, p2pk_spk(funder));
    // Anyone who rebuilds the transaction to keep the remainder breaks the owner's signature.
    let mut stolen = sg.tx.clone();
    stolen.outputs[to_owner[0]].script_public_key = p2pk_spk(funder);
    stolen.finalize();
    let v = kpf_protocol::verify::verify(&stolen, &sg.entries);
    assert!(!v.input_ok(j), "an output redirected after the owner signed must fail the vouch input");
    // A liquidation has no other signature: the pair's own script accepts the redirected output (only a close carries the closer's SIGHASH_ALL signature, which also covers it).
    assert_eq!(v.input_ok(0), !closer_signs, "{:?}: the pair's script does not look at where the vouch value goes", v.errors());
}

#[test]
fn every_oracle_shape_builds_signs_and_verifies() {
    let seeds = [41u8, 42, 31, 70, 46, 47, 60];
    let mut keys = KeySet::new();
    for s in seeds {
        keys.add_secret(&[s; 32]).unwrap();
    }
    let k = |s: u8| pubkey_of(&[s; 32]).unwrap();
    let (lk, sk, uk, stk, tk, ek) = (k(41), k(42), k(31), k(70), k(46), k(60));
    let mut c = Chain { n: 0, rows: vec![], keys };
    let r = MIN_FEE_RATE;
    let m = samples::market();
    let step = m.bond.step as u64;

    // The underwriter's slot, the stakes, the orders.
    let f = c.mint(uk, 30_100, 0);
    let sg = c.sign("create slot", &create_slot(&m, uk, 30_000 * KAS, 0, &[f], &uk, r).unwrap());
    let mut slot = nth(&sg, 1, Bond::new(uk, m.bond_market(), 0), 0);
    let f = c.mint(stk, 4_010, 0);
    let sg = c.sign("create stake", &create_stake(&m, stk, 4_000 * KAS, &[f], &stk, r).unwrap());
    let opener = nth(&sg, 1, Js::free(stk, m.judge_market()), 0);
    let f = c.mint(uk, 5_010, 0);
    let sg = c.sign("create the underwriter's stake", &create_stake(&m, uk, 5_000 * KAS, &[f], &uk, r).unwrap());
    let defence = nth(&sg, 1, Js::free(uk, m.judge_market()), 0);
    let lo = samples::order(&m, LONG, lk);
    let so = samples::order(&m, SHORT, sk);
    let f = c.mint(lk, 3_100, 1_000_000);
    let sg = c.sign("create long order", &create_order(&lo, 3_000 * KAS, &[f], &lk, r).unwrap());
    let lorder = nth(&sg, 1, lo.clone(), 1_000_000);
    let f = c.mint(sk, 5_100, 1_000_000);
    let sg = c.sign("create short order", &create_order(&so, 5_000 * KAS, &[f], &sk, r).unwrap());
    let sorder = nth(&sg, 1, so.clone(), 1_000_000);

    // T1' open: 1,000 units at 10 KAS, cover rate 6, premium 0.02 per term, expiry 9 steps (27,216,000).
    let terms = OpenTerms { n: 100_000_000_000, x: 1_000_000_000, cover_rate: 600_000_000, premium: 2_000_000, expiry: 9 * step as i64, lock: 7_000_000 };
    let f = c.mint(ek, 10, 0);
    let (b, pa) = open(&lorder, &sorder, &slot, &terms, &[f], &ek, r).unwrap();
    let sg = c.sign("open pair A", &b);
    let pair_a = nth(&sg, 2, pa, 7_000_000);
    let lorder = nth(&sg, 0, OOpen { size_left: lo.size_left - terms.n, ..lo.clone() }, 7_000_000);
    let sorder = nth(&sg, 1, OOpen { size_left: so.size_left - terms.n, ..so.clone() }, 7_000_000);
    slot = nth(&sg, 3, match &sg.created.iter().find(|(i, _, _)| *i == 3).unwrap().1 {
        OObj::Slot(b) => b.clone(),
        _ => unreachable!(),
    }, 7_000_000);
    assert_eq!(slot.s.counted_at(terms.expiry), 6_000 * KAS as i64);
    // A second pair from the orders' rests, expiry 11 steps.
    let terms_b = OpenTerms { expiry: 11 * step as i64, lock: 7_100_000, ..terms };
    let f = c.mint(ek, 10, 0);
    let (b, pb) = open(&lorder, &sorder, &slot, &terms_b, &[f], &ek, r).unwrap();
    let sg = c.sign("open pair B", &b);
    let pair_b = nth(&sg, 2, pb, 7_100_000);
    slot = nth(&sg, 3, match &sg.created.iter().find(|(i, _, _)| *i == 3).unwrap().1 {
        OObj::Slot(b) => b.clone(),
        _ => unreachable!(),
    }, 7_100_000);

    // A false liquidation of A's long, contested, refuted: the part restored, the bond paid.
    let vouch = c.mint(uk, 3_100, 0);
    let f = c.mint(ek, 10, 0);
    let (b, w) = propose(&pair_a, &ClaimTerms { kind: KIND_LIQ, side: LONG, n: terms.n, price: 920_000_000, t0: 7_999_000 }, &vouch, &[f], &ek, r).unwrap();
    let sg = c.sign("propose a liquidation", &b);
    assert_vouch_returned(&sg, &vouch, &ek, false, w.bond);
    // The vouch input funds a liquidation's bond: it must hold at least the bond, and what is left must not be dust; an
    // exact fit pays the underwriter nothing back (no output). Not part of the golden chain.
    {
        let term = ClaimTerms { kind: KIND_LIQ, side: LONG, n: terms.n, price: 920_000_000, t0: 7_999_000 };
        let fund = KeyUtxo { outpoint: TransactionOutpoint { transaction_id: TransactionId::from_bytes([0x11; 32]), index: 0 }, amount: 10 * KAS, daa: 0, key: ek };
        let with = |amount: u64| KeyUtxo { amount, ..vouch.clone() };
        let e = propose(&pair_a, &term, &with(w.bond as u64 - 1), &[fund.clone()], &ek, r).unwrap_err().to_string();
        assert!(e.contains("less than the") && e.contains("the claim's bond"), "{e}");
        let e = propose(&pair_a, &term, &with(w.bond as u64 + 1), &[fund.clone()], &ek, r).unwrap_err().to_string();
        assert!(e.contains("too small for an output of its own"), "{e}");
        let (b, _) = propose(&pair_a, &term, &with(w.bond as u64), &[fund.clone()], &ek, r).unwrap();
        let s = b.sign(&c.keys).unwrap();
        assert!(kpf_protocol::verify::verify(&s.tx, &s.entries).is_ok());
        assert!(s.tx.outputs.iter().all(|o| o.script_public_key != p2pk_spk(&uk)), "an exact fit leaves nothing to pay back");
        // A partial liquidation (n < s): the claim adds the bond and the carrier of the new part, and the vouch funds
        // both (live run 1: the funder paid the carrier and the cure refunded bond + carrier to the underwriter).
        let half = ClaimTerms { n: terms.n / 2, ..term };
        let (b, wh) = propose(&pair_a, &half, &vouch, &[fund.clone()], &ek, r).unwrap();
        let adds = funded_by_proposer(&pair_a, &wh);
        assert_eq!(adds, wh.bond + m.p.carrier, "a partial claim adds the bond and one carrier");
        assert_eq!(wh.refund, adds, "what the proposer funds is exactly the pending part's refund");
        let s = b.sign(&c.keys).unwrap();
        assert!(kpf_protocol::verify::verify(&s.tx, &s.entries).is_ok());
        assert_vouch_returned(&s, &vouch, &ek, false, adds);
        let e = propose(&pair_a, &half, &with(adds as u64 - 1), &[fund.clone()], &ek, r).unwrap_err().to_string();
        assert!(e.contains("the carrier of the new part"), "{e}");
        let (b, _) = propose(&pair_a, &half, &with(adds as u64), &[fund], &ek, r).unwrap();
        let s = b.sign(&c.keys).unwrap();
        assert!(kpf_protocol::verify::verify(&s.tx, &s.entries).is_ok());
        assert!(s.tx.outputs.iter().all(|o| o.script_public_key != p2pk_spk(&uk)), "an exact fit of bond + carrier leaves nothing to pay back");
    }
    let pend = nth(&sg, 0, w, 8_000_000);
    let f = c.mint(ek, 10, 0);
    let (b, cw, d) = contest(&pend, &opener, 50_000_000, &[f], &ek, r, &Trust::Untraced).unwrap();
    let sg = c.sign("contest", &b);
    let (cpart, dispute) = (nth(&sg, 0, cw, 8_000_100), nth(&sg, 2, d, 8_000_100));
    let receipt = nth(&sg, 1, Js::receipt(stk, m.judge_market(), kpf_protocol::judge::NO, opener.value as i64, 0, 8_000_000), 8_000_100);
    let f = c.mint(ek, 10, 0);
    let (b, dw, pool) = decide(&dispute, &cpart, &[f], &ek, r).unwrap();
    assert_eq!(dw.status, REFUTED);
    let sg = c.sign("resolve and decide (refuted)", &b);
    let (decided, pool) = (nth(&sg, 1, dw, 8_432_100), nth(&sg, 0, pool, 8_432_100));
    let f = c.mint(ek, 10, 0);
    let (b, s) = finalize(&decided, &[f], &ek, r).unwrap();
    let sg = c.sign("finalize refuted (restore)", &b);
    let Settlement::Restore { part, .. } = s else { panic!() };
    let restored = nth(&sg, 1, part, 8_600_000);
    let f = c.mint(ek, 10, 0);
    let (b, p2) = pool_settle(&pool, &[receipt], &[f], &ek, r).unwrap();
    let sg = c.sign("settle the opener's receipt", &b);
    let won = nth(&sg, 1, Js::free(stk, m.judge_market()), 8_600_000);
    c.sign("close the pool", &pool_close(&nth(&sg, 0, p2, 8_600_000), &ek, r).unwrap());

    // A true liquidation of the restored part, contested, defended, upheld: forfeit and keep.
    let vouch = c.mint(uk, 3_100, 0);
    let f = c.mint(ek, 10, 0);
    let (b, w) = propose(&restored, &ClaimTerms { kind: KIND_LIQ, side: LONG, n: terms.n, price: 920_000_000, t0: 8_999_000 }, &vouch, &[f], &ek, r).unwrap();
    let sg = c.sign("propose again", &b);
    assert_vouch_returned(&sg, &vouch, &ek, false, w.bond);
    let birth = sg.tx.clone();
    let pend = nth(&sg, 0, w, 9_000_000);
    let opener2 = won; // the winner's stake came back fresh: too young to open a dispute on this claim
    let f = c.mint(stk, 4_010, 0);
    let sg2 = c.sign("create a second stake", &create_stake(&m, stk, 4_000 * KAS, &[f], &stk, r).unwrap());
    let opener3 = nth(&sg2, 1, Js::free(stk, m.judge_market()), 0);
    assert!(contest(&pend, &opener2, 50_000_000, &[], &ek, r, &Trust::Untraced).is_err(), "stake younger than M_age before the claim");
    let f = c.mint(ek, 10, 0);
    // Review 7 (R7-F2): the claim traced to its propose before the stake is committed.
    let ct = trace_claim(pend.id.unwrap(), &birth, &pend.s.redeem(kpf_protocol::oracle_artifacts::kit())).expect("the claim traces to its propose");
    assert_eq!(ct.pair_in, restored.op);
    let (b, cw, d) = contest(&pend, &opener3, 50_000_000, &[f], &ek, r, &Trust::Traced(&ct)).unwrap();
    let sg = c.sign("contest a true claim", &b);
    let opening = sg.tx.clone();
    let (cpart, dispute) = (nth(&sg, 0, cw, 9_000_100), nth(&sg, 2, d, 9_000_100));
    let r_no = nth(&sg, 1, Js::receipt(stk, m.judge_market(), kpf_protocol::judge::NO, 4_000 * KAS as i64, 0, 9_000_000), 9_000_100);
    let f = c.mint(ek, 10, 0);
    let dt = trace_dispute(&dispute, &opening, &birth).expect("the dispute traces to its opening and its claim to a propose");
    assert_eq!(dt, ct);
    let (b, d2) = deposit(&dispute, YES, &[defence.clone()], &[f], &ek, r, &Trust::Traced(&dt)).unwrap();
    let sg = c.sign("deposit the defence", &b);
    let dispute = nth(&sg, 0, d2, 9_000_200);
    let r_yes = nth(&sg, 1, Js::receipt(uk, m.judge_market(), YES, 5_000 * KAS as i64, 0, 9_000_000), 9_000_200);
    let f = c.mint(ek, 10, 0);
    let (b, dw, pool) = decide(&dispute, &cpart, &[f], &ek, r).unwrap();
    assert_eq!(dw.status, UPHELD);
    let sg = c.sign("resolve and decide (upheld)", &b);
    let (decided, pool) = (nth(&sg, 1, dw, 9_600_000), nth(&sg, 0, pool, 9_600_000));
    let f = c.mint(ek, 10, 0);
    let (b, s) = finalize(&decided, &[f], &ek, r).unwrap();
    let sg = c.sign("finalize upheld (forfeit)", &b);
    let Settlement::Forfeit { part, .. } = s else { panic!() };
    let forfeited = nth(&sg, 1, part, 9_600_000);
    let f = c.mint(ek, 10, 0);
    let (b, p2) = pool_settle(&pool, &[r_yes, r_no], &[f], &ek, r).unwrap();
    let sg = c.sign("settle a winning and a losing receipt", &b);
    let won_yes = nth(&sg, 1, Js::free(uk, m.judge_market()), 9_600_000);
    c.sign("close the pool with a burn", &pool_close(&nth(&sg, 0, p2, 9_600_000), &ek, r).unwrap());

    // B: a liquidation the long cures; a renewal; listings; a transfer; a mutual close.
    let vouch = c.mint(uk, 3_100, 0);
    let f = c.mint(ek, 10, 0);
    let (b, w) = propose(&pair_b, &ClaimTerms { kind: KIND_LIQ, side: LONG, n: terms.n, price: 920_000_000, t0: 7_999_000 }, &vouch, &[f], &ek, r).unwrap();
    let sg = c.sign("propose on B", &b);
    assert_vouch_returned(&sg, &vouch, &ek, false, w.bond);
    let pend = nth(&sg, 0, w, 8_000_000);
    let f = c.mint(lk, 2_000, 0);
    let (b, cured) = cure(&pend, &[f], &lk, r).unwrap();
    let sg = c.sign("cure", &b);
    let pair_b = nth(&sg, 1, cured, 8_100_000);
    let f = c.mint(ek, 10, 0);
    let (b, rs) = renew(&[pair_b.clone()], &slot, 30_240_000, &[f], &ek, r).unwrap();
    let sg = c.sign("renew B", &b);
    let pair_b = nth(&sg, 0, rs[0].clone(), 30_240_000);
    slot = nth(&sg, 1, match &sg.created.iter().find(|(i, _, _)| *i == 1).unwrap().1 {
        OObj::Slot(b) => b.clone(),
        _ => unreachable!(),
    }, 30_240_000);
    let f = c.mint(ek, 10, 0);
    let (b, a) = amend(&pair_b, LONG, 1_000_000_000, 0, 0, &[f], &ek, r).unwrap();
    let sg = c.sign("amend: list the long", &b);
    let listed = nth(&sg, 0, a, 30_300_000);
    let f = c.mint(tk, 2_000, 0);
    let (b, t) = transfer(&listed, LONG, 1_000_000_000, listed.s.bl, tk, &[f], &tk, r).unwrap();
    let sg = c.sign("transfer the long to a signing taker", &b);
    let moved = nth(&sg, 1, t, 30_400_000);
    let f = c.mint(ek, 10, 0);
    let (b, a) = amend(&moved, LONG, 1_000_000_000, 0, 0, &[f], &ek, r).unwrap();
    let sg = c.sign("amend: the taker lists", &b);
    let l1 = nth(&sg, 0, a, 30_500_000);
    let f = c.mint(ek, 10, 0);
    let (b, a) = amend(&l1, SHORT, 1_000_000_000, 0, 0, &[f], &ek, r).unwrap();
    let sg = c.sign("amend: the short lists", &b);
    let both = nth(&sg, 0, a, 30_600_000);
    let f = c.mint(ek, 10, 0);
    c.sign("mutual close", &mutual_close(&both, 1_000_000_000, &[f], &ek, r).unwrap());
    // The forfeited part lapses (its owner holds both sides) and settles at its entry.
    let f = c.mint(ek, 10, 0);
    c.sign("lapse settle", &lapse_settle(&forfeited, &[f], &ek, r).unwrap());

    // A third pair closed cooperatively.
    let lo3 = samples::order(&m, LONG, lk);
    let so3 = samples::order(&m, SHORT, sk);
    let f = c.mint(lk, 3_100, 20_000_000);
    let sg = c.sign("create long order 3", &create_order(&lo3, 3_000 * KAS, &[f], &lk, r).unwrap());
    let l3 = nth(&sg, 1, lo3, 20_000_000);
    let f = c.mint(sk, 5_100, 20_000_000);
    let sg = c.sign("create short order 3", &create_order(&so3, 5_000 * KAS, &[f], &sk, r).unwrap());
    let s3 = nth(&sg, 1, so3, 20_000_000);
    let f = c.mint(ek, 10, 0);
    let terms_c = OpenTerms { expiry: 15 * step as i64, lock: 30_300_000, ..terms };
    let (b, pc) = open(&l3, &s3, &slot, &terms_c, &[f], &ek, r).unwrap();
    let sg = c.sign("open pair C", &b);
    let pair_c = nth(&sg, 2, pc, 30_300_000);
    slot = nth(&sg, 3, match &sg.created.iter().find(|(i, _, _)| *i == 3).unwrap().1 {
        OObj::Slot(b) => b.clone(),
        _ => unreachable!(),
    }, 30_300_000);
    c.sign("cooperative close", &coop_close(&pair_c, 1_000 * KAS, r).unwrap());

    // The slot: advance, split, unbond once every cover's liability ended, withdraw.
    let f = c.mint(ek, 10, 0);
    let (b, b2) = slot_advance(&slot, 1, 40_000_000, &[f], &ek, r).unwrap();
    let sg = c.sign("advance the slot", &b);
    slot = nth(&sg, 0, b2, 40_000_000);
    let f = c.mint(ek, 10, 0);
    let (b, ba, _bb) = slot_split(&slot, &slot.s.ring.clone(), 29_000 * KAS, &[f], &ek, r).unwrap();
    let sg = c.sign("split the slot", &b);
    let child = nth(&sg, 0, ba, 40_100_000);
    let last = (child.s.j0 as usize..child.s.j0 as usize + RING).rev().find(|&j| child.s.ring[j - child.s.j0 as usize] != 0).map(|j| j as i64 + 1).unwrap_or(child.s.j0);
    let steps = last - child.s.j0;
    let free_at = (last * m.bond.step + m.bond.tail) as u64;
    let f = c.mint(ek, 10, 0);
    let (b, ub) = slot_unbond(&child, steps, free_at, &[f], &ek, r).unwrap();
    let sg = c.sign("unbond child A", &b);
    let unb = nth(&sg, 0, ub, free_at);
    c.sign("withdraw child A", &slot_withdraw(&unb, &uk, r).unwrap());
    // A stake leaves: unbond, withdraw.
    let f = c.mint(ek, 10, 0);
    let (b, su) = stake_unbond(&won_yes, &[f], &ek, r).unwrap();
    let sg = c.sign("unbond a stake", &b);
    c.sign("withdraw a stake", &stake_withdraw(&nth(&sg, 0, su, 10_000_000), &uk, r).unwrap());

    // A close claim (kind 1): the long closes at a vouched 10.5 on a fourth pair.
    let lo4 = samples::order(&m, LONG, lk);
    let so4 = samples::order(&m, SHORT, sk);
    let f = c.mint(lk, 3_100, 1_000_000);
    let sg = c.sign("create long order 4", &create_order(&lo4, 3_000 * KAS, &[f], &lk, r).unwrap());
    let l4 = nth(&sg, 1, lo4, 1_000_000);
    let f = c.mint(sk, 5_100, 1_000_000);
    let sg = c.sign("create short order 4", &create_order(&so4, 5_000 * KAS, &[f], &sk, r).unwrap());
    let s4 = nth(&sg, 1, so4, 1_000_000);
    let f = c.mint(uk, 20_100, 0);
    let sg = c.sign("create a second slot", &create_slot(&m, uk, 20_000 * KAS, 0, &[f], &uk, r).unwrap());
    let slot2 = nth(&sg, 1, Bond::new(uk, m.bond_market(), 0), 0);
    let f = c.mint(ek, 10, 0);
    let (b, pd) = open(&l4, &s4, &slot2, &terms, &[f], &ek, r).unwrap();
    let sg = c.sign("open pair D", &b);
    let pair_d = nth(&sg, 2, pd, 7_000_000);
    // Review 11: a close is the party's own (no vouch input): the long prices it and posts the bond.
    let f = c.mint(lk, 1_600, 0);
    let vouch = c.mint(uk, 3_100, 0);
    assert!(propose(&pair_d, &ClaimTerms { kind: KIND_CLOSE, side: LONG, n: terms.n, price: 1_050_000_000, t0: 7_999_000 }, &vouch, &[f.clone()], &lk, r).is_err(), "propose builds liquidations only");
    let (b, w) = propose_close(&pair_d, LONG, terms.n, 1_050_000_000, 7_999_000, &[f], &lk, r).unwrap();
    let sg = c.sign("propose a close", &b);
    assert!(sg.tx.outputs.iter().all(|o| o.script_public_key != p2pk_spk(&uk)), "no underwriter output: no vouch input");
    let outs_contract: i64 = sg.output_labels.iter().zip(&sg.tx.outputs).filter(|(l, _)| l.starts_with("pending part")).map(|(_, o)| o.value as i64).sum();
    assert_eq!(outs_contract, pair_d.value as i64 + w.bond, "the closer posts the bond");
    let pend = nth(&sg, 0, w, 8_000_000);
    let f = c.mint(ek, 10, 0);
    c.sign("finalize the close", &finalize(&pend, &[f], &ek, r).unwrap().0);

    // The golden vectors.
    if std::env::var("KPF_GOLDEN").as_deref() == Ok("print") {
        for (n, id, h) in &c.rows {
            println!("    (\"{n}\", \"{id}\", \"{h}\"),");
        }
    } else if !GOLDEN.is_empty() {
        assert_eq!(c.rows.len(), GOLDEN.len());
        for ((n, id, h), (gn, gid, gh)) in c.rows.iter().zip(GOLDEN) {
            assert_eq!((n.as_str(), id.as_str(), h.as_str()), (*gn, *gid, *gh), "{n}: a contract or a builder rule changed (KPF_GOLDEN=print)");
        }
    }
    println!("{} oracle transactions built, signed and verified", c.rows.len());
}

/// Live run 2: a renewal of a 1-unit pair failed verification, "mass exceeds block limits: storage: 510287", because its
/// 0.02 KAS premium had an output of its own (KIP-9 charges 10^12 / value grams per output: 500,000 for 0.02 KAS, the
/// whole block limit). A 1-unit pair with the testnet defaults is opened, claimed, cured, renewed, claimed again,
/// settled and lapse-settled within the block limits: the premium joins the underwriter's change when the underwriter
/// funds the transaction, or one output with an underwriter UTXO; otherwise the builder refuses and names the output
/// and the least value it would need. Not part of the golden chain.
#[test]
fn a_one_unit_pair_with_the_testnet_defaults_fits_the_mass_limits_on_every_path() {
    let seeds = [41u8, 42, 31, 60];
    let mut keys = KeySet::new();
    for s in seeds {
        keys.add_secret(&[s; 32]).unwrap();
    }
    let k = |s: u8| pubkey_of(&[s; 32]).unwrap();
    let (lk, sk, uk, ek) = (k(41), k(42), k(31), k(60));
    let mut c = Chain { n: 100, rows: vec![], keys };
    let r = MIN_FEE_RATE;
    let m = samples::market();
    let step = m.bond.step;
    let unit = m.p.scale;
    let f = c.mint(uk, 5_010, 0);
    let sg = c.sign("create slot", &create_slot(&m, uk, 1_000 * KAS, 0, &[f], &uk, r).unwrap());
    let slot = nth(&sg, 1, Bond::new(uk, m.bond_market(), 0), 0);
    let lo = OOpen { size_left: unit, ..samples::order(&m, LONG, lk) };
    let so = OOpen { size_left: unit, ..samples::order(&m, SHORT, sk) };
    let f = c.mint(lk, 10, 1_000_000);
    let sg = c.sign("create long order", &create_order(&lo, 3 * KAS, &[f], &lk, r).unwrap());
    let lorder = nth(&sg, 1, lo.clone(), 1_000_000);
    let f = c.mint(sk, 10, 1_000_000);
    let sg = c.sign("create short order", &create_order(&so, 4 * KAS, &[f], &sk, r).unwrap());
    let sorder = nth(&sg, 1, so.clone(), 1_000_000);
    let terms = OpenTerms { n: unit, x: 1_000_000_000, cover_rate: 600_000_000, premium: 2_000_000, expiry: 9 * step, lock: 7_000_000 };
    // An executor funding the open: the 0.02 KAS premium alone cannot be mined, and the builder says so.
    let e = open(&lorder, &sorder, &slot, &terms, &[c.mint(ek, 10, 0)], &ek, r).unwrap_err().to_string();
    assert!(e.contains("(premium, 0.02 KAS) is too small to be mined: at least") && e.contains("--uw-utxo"), "{e}");
    // With an underwriter UTXO the premium joins it in one output.
    let extra = c.mint(uk, 1, 0);
    let (b, _) = open_with(&lorder, &sorder, &slot, &terms, &[c.mint(ek, 10, 0)], &ek, r, Some(&extra)).unwrap();
    let sg = c.sign("open, the premium with an underwriter UTXO", &b);
    let to_uw: Vec<u64> = sg.tx.outputs.iter().filter(|o| o.script_public_key == p2pk_spk(&uk)).map(|o| o.value).collect();
    assert_eq!(to_uw, vec![KAS + 2_000_000], "one output: the underwriter's UTXO and the premium");
    // The underwriter funding it: the premium is in its change.
    let (b, p) = open(&lorder, &sorder, &slot, &terms, &[c.mint(uk, 10, 0)], &uk, r).unwrap();
    assert!(!b.output_labels.iter().any(|l| l == "premium"), "{:?}", b.output_labels);
    let sg = c.sign("open, funded by the underwriter", &b);
    assert!(sg.mass.within_block_limits(), "{:?}", sg.mass);
    let pair = nth(&sg, 2, p, 7_000_000);
    let slot = nth(&sg, 3, match &sg.created.iter().find(|(i, _, _)| *i == 3).unwrap().1 {
        OObj::Slot(b) => b.clone(),
        _ => unreachable!(),
    }, 7_000_000);
    // A true liquidation of the long at 9.20, cured.
    let vouch = c.mint(uk, 4, 0);
    let (b, w) = propose(&pair, &ClaimTerms { kind: KIND_LIQ, side: LONG, n: unit, price: 920_000_000, t0: 7_999_000 }, &vouch, &[c.mint(ek, 10, 0)], &ek, r).unwrap();
    let sg = c.sign("propose a liquidation of the 1-unit pair", &b);
    let pend = nth(&sg, 0, w, 8_000_000);
    let (b, cured) = cure(&pend, &[c.mint(lk, 10, 0)], &lk, r).unwrap();
    let sg = c.sign("cure", &b);
    let pair = nth(&sg, 1, cured, 8_100_000);
    // The renewal: refused with an executor's funding alone, accepted with the underwriter's.
    let lock = (9 * step - step) as u64;
    let e = renew(&[pair.clone()], &slot, lock, &[c.mint(ek, 10, 0)], &ek, r).unwrap_err().to_string();
    assert!(e.contains("(premium, 0.02 KAS) is too small to be mined"), "{e}");
    let extra = c.mint(uk, 1, 0);
    let (b, _) = renew_with(&[pair.clone()], &slot, lock, &[c.mint(ek, 10, 0)], &ek, r, Some(&extra)).unwrap();
    c.sign("renew, the premium with an underwriter UTXO", &b);
    let (b, rs) = renew(&[pair.clone()], &slot, lock, &[c.mint(uk, 10, 0)], &uk, r).unwrap();
    let sg = c.sign("renew, funded by the underwriter", &b);
    assert!(sg.mass.within_block_limits(), "{:?}", sg.mass);
    let pair = nth(&sg, 0, rs[0].clone(), lock);
    // A second liquidation, uncontested: the forfeit, then the lapse settle of the forfeited part.
    let t0 = (lock + 1_000_000) as i64;
    let vouch = c.mint(uk, 4, 0);
    let (b, w) = propose(&pair, &ClaimTerms { kind: KIND_LIQ, side: LONG, n: unit, price: 900_000_000, t0 }, &vouch, &[c.mint(ek, 10, 0)], &ek, r).unwrap();
    let sg = c.sign("propose again", &b);
    let pend = nth(&sg, 0, w, t0 as u64);
    let (b, s) = finalize(&pend, &[c.mint(ek, 10, 0)], &ek, r).unwrap();
    let sg = c.sign("finalize: forfeit", &b);
    let Settlement::Forfeit { part, .. } = s else { panic!("{s:?}") };
    let forfeited = nth(&sg, 1, part, t0 as u64 + 300_000);
    let f = c.mint(ek, 10, 0);
    let sg = c.sign("lapse settle", &lapse_settle(&forfeited, &[f], &ek, r).unwrap());
    assert!(sg.mass.within_block_limits(), "{:?}", sg.mass);
    // The wallet's text names the premium for this pair.
    let wn = payout_warnings(&m, unit, 100_000_000, 200_000_000, 600_000_000, 2_000_000);
    assert!(wn.iter().any(|x| x.contains("the premium of a term is 0.02")), "{wn:?}");
}
