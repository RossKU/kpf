//! Review T20, the command line (step E): the reviewer's test. It is a module of `clearing_cli.rs` (whose helpers
//! it uses) and runs with it: `cargo test -p kpf-cli --test clearing_cli t20_`. A test of an open finding passes
//! while the defect stands ("YN is open:").

use super::*;

/// Y5, open, high for whoever runs the round (offline, a dry run built and verified by the tool). `exec-offers`
/// values an offered account by its coins and what its futures legs gained at the Executor's price, and holds it to
/// the shard by the id its own state says (`x.shard == shard.sid`): a number anyone writes. It does not ask that
/// the account and the note are under the shard's covenant id. Objects under an id of somebody's own making (a
/// genesis needs no script of the library) that say the shard's id and legs that are in no books are valued the
/// same, and taken: `KpfTOffer.take` shows no shard. Here the honest account's and note's files are given with
/// another covenant id: the round values the account at 25 KAS and takes it for 7.
#[test]
fn t20_y5_exec_offers_takes_an_account_that_is_not_under_its_shards_covenant_id() {
    let mut h = H::new("t20y5");
    let funder = h.key("funder");
    let (me, exec, watch) = (h.key("me"), h.key("exec"), h.key("watch"));
    let committee_file = h.p("committee.json");
    h.build(&funder, &["committee-create", "--daa", "30000", "--out", &committee_file]);
    let feed = h.p("feed.txt");
    std::fs::write(&feed, FEED).unwrap();
    let market = h.p("market.json");
    h.ok(&["c-market", "--committee", &committee_file, "--feed", &feed, "--out", &market]);
    let (lib_dir, _) = h.build(&funder, &["lib-create", "--copies", "1"]);
    let genesis = tx_file(&lib_dir);
    let (bd, _) = h.build(&funder, &["registry-create", "--lib", &genesis, "--copies", "2"]);
    let (registry, anchors) = (tx_file(&bd), h.objs(&bd, "anchor", 33_060));
    let script = |h: &H, name: &str| h.obj(&lib_dir, &format!("script-{name}"), 33_050);
    let (d, out) = h.build(&exec, &["shard-open", "--lib", &genesis, "--anchor", &anchors[0], "--script", &script(&h, "KpfTShardOpen"), "--registry", &registry, "--market1", &market, "--held", "50", "--dispute-daa", "50"]);
    let shard0 = h.obj(&d, "shard", 33_100);
    let seed = out.split("seed ").nth(1).and_then(|s| s.get(..64)).expect("the shard's seed").to_string();
    let (d, _) = h.build(&me, &["acct-open", "--shard", &shard0, "--anchor", &anchors[1], "--script", &script(&h, "KpfTOpenC"), "--registry", &registry, "--seed", &seed, "--market1", &market, "--key", &exec, "--a", &me, "--b", &exec, "--a-margin", "20", "--dispute-daa", "50"]);
    let account0 = h.obj(&d, "covered account", 33_110);
    let coin = |h: &H, name: &str, daa: u64| -> String {
        let p = h.p(&format!("funding-{name}.json"));
        std::fs::write(&p, serde_json::to_string(&json!([{ "txid": format!("{:064x}", 0x5eed_a000u64 + daa), "index": 0, "amount": 100_000u64 * 100_000_000, "daa": daa }])).unwrap()).unwrap();
        p
    };
    let outd = h.p("out-entry");
    h.ok(&["acct-enter", "--account", &account0, "--shard", &shard0, "--seed", &seed, "--market", &market, "--dir", "long", "--units", "10", "--price", "10", "--more", "5", "--t0", "33150", "--script", &script(&h, "KpfTEnterS"), "--key", &exec, "--funder", &me, "--funding", &coin(&h, "entry", 33_155), "--out-dir", &outd]);
    let entry = h.obj(&format!("{outd}/dry-run"), "statement", 33_160);
    let (d, _) = h.build(&watch, &["stated-settle", "--stated", &entry, "--script", &script(&h, "KpfTChangeSettle"), "--daa", "33300"]);
    let account1 = h.obj(&d, "covered account", 33_310);
    let offer_s = script(&h, "KpfTOffer");
    let outd = h.p("out-offer");
    h.ok(&["acct-offer", "--account", &account1, "--price", "7", "--script", &offer_s, "--funder", &me, "--funding", &coin(&h, "offer", 50_000), "--out-dir", &outd]);
    let d = format!("{outd}/dry-run");
    let (offered, note) = (h.obj(&d, "covered account", 50_010), h.obj(&d, "offer", 50_010));
    let shard1 = h.obj(&format!("{}/dry-run", h.p("out-entry")), "shard", 33_160);
    // The two files as they are say the shard's covenant id; given with another, they are of objects that no
    // script of the library wrote under the shard's id.
    let fake = h.p("fake");
    std::fs::create_dir_all(&fake).unwrap();
    let other = "ab".repeat(32);
    for (name, f) in [("account.json", &offered), ("offer.json", &note)] {
        let mut v = read(f);
        assert_eq!(v["covenantId"], read(&shard1)["covenantId"], "the honest file is under the shard's id");
        v["covenantId"] = json!(other);
        std::fs::write(format!("{fake}/{name}"), serde_json::to_string_pretty(&v).unwrap()).unwrap();
    }
    let (f, o) = (coin(&h, "roundy5", 60_000), h.p("out-roundy5"));
    let (ok, out, err) = h.run(&["exec-offers", "--dir", &fake, "--shard", &shard1, "--market", &market, "--price", "10", "--take-max", "30", "--script", &offer_s, "--funder", &watch, "--funding", &f, "--out-dir", &o]);
    assert!(ok && out.contains("worth 25 KAS at 10") && out.contains("TAKEN") && out.contains("for 7 KAS") && out.contains("not submitted"), "Y5 is open: the round takes an account that is not under the shard's covenant id\n{out}\n{err}");
    // (What it would send spends the two objects under the other id, and pays the account's user 7.2 KAS.)
    assert_eq!(paid(&format!("{o}/dry-run"), &me), 7 * KAS + KAS / 5);
}
