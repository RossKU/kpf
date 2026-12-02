//! Review T20, the command line (step E): the reviewer's test. It is a module of `clearing_cli.rs` (whose helpers
//! it uses) and runs with it: `cargo test -p kpf-cli --test clearing_cli t20_`. A test of an open finding passes
//! while the defect stands ("YN is open:"); of a closed one, by showing the attack refused ("YN is closed:").

use super::*;

/// Y5 and Y10, closed (offline, dry runs built and verified by the tool). First round: `exec-offers` held an
/// offered account to the shard by the id its own state says, and took one given under another covenant id. Second
/// round (Y5): the account and the note are held to the covenant id of the shard's file, in `exec-offers` and in
/// `offer-take --shard`; but the shard's file was held to nothing, and the three under an id of somebody's own
/// making were taken (Y10). Third round: both commands ask for the registry the shard is of (`--registry
/// REGISTRY-tx.json`, whose id is computed from its transaction) or for `--registry-unchecked`: the three files
/// under another id are refused against the registry, and taken only by whoever says it did not look.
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
    let (d, out) = h.build(&exec, &["shard-open", "--lib", &genesis, "--anchor", &anchors[0], "--script", &script(&h, "KpfTShardOpen"), "--registry", &registry, "--market1", &market, "--held", "50", "--dispute-daa", "600"]);
    let shard0 = h.obj(&d, "shard", 33_100);
    let seed = out.split("seed ").nth(1).and_then(|s| s.get(..64)).expect("the shard's seed").to_string();
    let (d, _) = h.build(&me, &["acct-open", "--shard", &shard0, "--anchor", &anchors[1], "--script", &script(&h, "KpfTOpenC"), "--registry", &registry, "--seed", &seed, "--market1", &market, "--key", &exec, "--a", &me, "--b", &exec, "--a-margin", "20", "--dispute-daa", "600"]);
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
    let take_s = script(&h, "KpfTOfferTake");
    let outd = h.p("out-offer");
    h.ok(&["acct-offer", "--account", &account1, "--price", "7", "--script", &offer_s, "--funder", &me, "--funding", &coin(&h, "offer", 50_000), "--out-dir", &outd]);
    let d = format!("{outd}/dry-run");
    let (offered, note) = (h.obj(&d, "covered account", 50_010), h.obj(&d, "offer", 50_010));
    let shard1 = h.obj(&format!("{}/dry-run", h.p("out-entry")), "shard", 33_160);
    // The files as they are say the shard's covenant id. Copies of them under another: `fake` has the account and
    // the note under it, `half` the note alone, `apart` a copy of the shard's file under it.
    let other = "ab".repeat(32);
    let copy = |dir: &str, name: &str, f: &str, moved: bool| -> String {
        std::fs::create_dir_all(dir).unwrap();
        let mut v = read(f);
        assert_eq!(v["covenantId"], read(&shard1)["covenantId"], "the honest file is under the shard's id");
        if moved {
            v["covenantId"] = json!(other);
        }
        let p = format!("{dir}/{name}");
        std::fs::write(&p, serde_json::to_string_pretty(&v).unwrap()).unwrap();
        p
    };
    let (fake, half, apart) = (h.p("fake"), h.p("half"), h.p("apart"));
    let (fake_account, fake_note) = (copy(&fake, "account.json", &offered, true), copy(&fake, "offer.json", &note, true));
    copy(&half, "account.json", &offered, false);
    copy(&half, "offer.json", &note, true);
    let fake_shard = copy(&apart, "shard.json", &shard1, true);
    let by_registry: [&str; 2] = ["--registry", &registry];
    let round = |h: &H, dir: &str, shard: &str, more: &[&str], tag: &str| -> (bool, String, String) {
        let (f, o) = (coin(h, &format!("round{tag}"), 60_000), h.p(&format!("out-round{tag}")));
        let mut v = vec!["exec-offers", "--dir", dir, "--shard", shard, "--market", &market, "--price", "10", "--take-max", "30", "--script", &take_s, "--funder", &watch, "--funding", &f, "--out-dir", &o];
        v.extend(more);
        h.run(&v)
    };
    let take = |h: &H, account: &str, offer: &str, more: &[&str], tag: &str| -> (bool, String, String) {
        let (f, o) = (coin(h, &format!("take{tag}"), 60_000), h.p(&format!("out-take{tag}")));
        let mut v = vec!["offer-take", "--account", account, "--offer", offer, "--script", &take_s, "--funder", &watch, "--funding", &f, "--out-dir", &o];
        v.extend(more);
        h.run(&v)
    };
    // Y5: the honest shard and its registry; the account or the note under another id.
    for (dir, tag) in [(&fake, "y5a"), (&half, "y5b")] {
        let (ok, out, err) = round(&h, dir, &shard1, &by_registry, tag);
        assert!(ok && out.contains("is not under the id of the shard's file") && out.contains("nothing is taken this round") && !out.contains("TAKEN"), "Y5 is closed: nothing under another covenant id is taken\n{out}\n{err}");
    }
    let (ok, out, err) = round(&h, &d, &shard1, &by_registry, "y5c");
    assert!(ok && out.contains("TAKEN") && out.contains("for 7 KAS"), "the honest files are taken\n{out}\n{err}");
    let (ok, _, err) = take(&h, &offered, &note, &[], "a");
    assert!(!ok && err.contains("give --shard FILE"), "{err}");
    for (account, offer, tag) in [(&fake_account, &fake_note, "b"), (&offered, &fake_note, "c")] {
        let (ok, _, err) = take(&h, account, offer, &["--shard", &shard1, "--registry", &registry], tag);
        assert!(!ok && err.contains("REFUSED: the account is not of the shard"), "Y5 is closed: {err}");
    }
    // Y10: a registry must be given, to both commands.
    let (ok, _, err) = round(&h, &d, &shard1, &[], "y10a");
    assert!(!ok && err.contains("give --registry REGISTRY-tx.json"), "Y10 is closed: {err}");
    let (ok, _, err) = take(&h, &offered, &note, &["--shard", &shard1], "y10b");
    assert!(!ok && err.contains("give --registry REGISTRY-tx.json"), "Y10 is closed: {err}");
    // The three files under the other id, against the registry: refused (the registry's id is computed from its
    // transaction, `registry_check`: read, not attacked here).
    let (ok, out, err) = round(&h, &fake, &fake_shard, &by_registry, "y10c");
    assert!(!ok && err.contains("is not under the id of the registry") && !out.contains("TAKEN"), "Y10 is closed: {err}");
    let (ok, out, err) = take(&h, &fake_account, &fake_note, &["--shard", &fake_shard, "--registry", &registry], "y10d");
    assert!(!ok && err.contains("is not under the id of the registry") && !out.contains("taken for"), "Y10 is closed: {err}");
    // (Whoever says it did not look takes them, with a warning: the way out the command names.)
    let (ok, out, _) = round(&h, &fake, &fake_shard, &["--registry-unchecked"], "y10e");
    assert!(ok && out.contains("WARNING: the registry the shard's file is under was NOT checked") && out.contains("TAKEN"), "{out}");
    // An honest take, by the registry.
    let (ok, out, err) = take(&h, &offered, &note, &["--shard", &shard1, "--registry", &registry], "ok");
    assert!(ok && out.contains("taken for 7 KAS"), "{out}\n{err}");
}
