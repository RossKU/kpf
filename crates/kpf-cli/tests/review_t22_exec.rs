//! Review T22, the command line: the reviewer's tests, turned round where the finding is closed. A module of
//! `clearing_cli.rs` (whose helpers it uses), as `auditT20_cli.rs` is: `cargo test -p kpf-cli --test clearing_cli t22_`.

use super::*;

/// What every test of this file starts from: a reserve of 50 KAS, a position of 25 KAS entered long, 10 units from 10
/// and settled, and a bid of the clearing party (15 units of the long at 12). All dry runs, built by the tool.
struct World {
    market: String,
    lib_dir: String,
    genesis: String,
    registry: String,
    funders: (String, String, String),
    entry: String,
    reserve1: String,
    position1: String,
    bid: String,
}

fn world(h: &mut H, tag: &str) -> World {
    let funder = h.key("funder");
    let (me, exec, watch) = (h.key("me"), h.key("exec"), h.key("watch"));
    let committee_file = h.p("committee.json");
    h.build(&funder, &["committee", "create", "--daa", "30000", "--out", &committee_file]);
    let feed = h.p("feed.txt");
    std::fs::write(&feed, FEED).unwrap();
    let market = h.p("market.json");
    h.ok(&["market", "create", "--committee", &committee_file, "--feed", &feed, "--out", &market]);
    let (lib_dir, _) = h.build(&funder, &["library", "create", "--copies", "1"]);
    let genesis = tx_file(&lib_dir);
    let (bd, _) = h.build(&funder, &["registry", "create", "--lib", &genesis, "--copies", "3"]);
    let (registry, anchors) = (tx_file(&bd), h.objs(&bd, "anchor", 33_060));
    let script = |h: &H, name: &str| h.obj(&lib_dir, &format!("script-{name}"), 33_050);
    let (d, out) = h.build(&exec, &["reserve", "open", "--lib", &genesis, "--anchor", &anchors[0], "--script", &script(h, "KpfResOpen"), "--registry", &registry, "--market1", &market, "--held", "50", "--dispute-period", "600"]);
    let reserve0 = h.obj(&d, "reserve", 33_100);
    let seed = out.split("seed ").nth(1).and_then(|s| s.get(..64)).expect("the reserve's seed").to_string();
    let (d, _) = h.build(&me, &["position", "open", "--reserve", &reserve0, "--anchor", &anchors[1], "--script", &script(h, "KpfBackedOpen"), "--registry", &registry, "--seed", &seed, "--market1", &market, "--key", &exec, "--a", &me, "--b", &exec, "--a-margin", "20", "--dispute-period", "600"]);
    let position0 = h.obj(&d, "reserve-backed position", 33_110);
    let coin = |h: &H, name: &str, daa: u64| -> String {
        let p = h.p(&format!("funding-{tag}-{name}.json"));
        std::fs::write(&p, serde_json::to_string(&json!([{ "txid": format!("{:064x}", 0x5eed_c000u64 + daa), "index": 0, "amount": 100_000u64 * 100_000_000, "daa": daa }])).unwrap()).unwrap();
        p
    };
    let outd = h.p("out-entry");
    h.ok(&["leg", "open", "--position", &position0, "--reserve", &reserve0, "--seed", &seed, "--market", &market, "--direction", "long", "--units", "10", "--price", "10", "--more", "5", "--t0", "33150", "--script", &script(h, "KpfBackedOpenLeg"), "--key", &exec, "--funder", &me, "--funding", &coin(h, "entry", 33_155), "--out-dir", &outd]);
    let d = format!("{outd}/dry-run");
    let (entry, reserve1) = (h.obj(&d, "statement", 33_160), h.obj(&d, "reserve", 33_160));
    let (d, _) = h.build(&watch, &["statement", "apply", "--statement", &entry, "--script", &script(h, "KpfStmtApply"), "--daa", "33300"]);
    let position1 = h.obj(&d, "reserve-backed position", 33_310);
    let (d, _) = h.build(&exec, &["bid", "place", "--reserve", &reserve1, "--market", &market, "--direction", "long", "--price", "12", "--units", "15", "--coins", "100", "--coins-a-unit", "3", "--anchor", &anchors[2], "--registry", &registry, "--script", &script(h, "KpfBidPlace")]);
    let bid = h.obj(&d, "bid", 40_000);
    for name in ["KpfStmtApply", "KpfStmtVoid", "KpfStmtState", "KpfBidPlace"] {
        script(h, name);
    }
    World { market, lib_dir, genesis, registry, funders: (me, exec, watch), entry, reserve1, position1, bid }
}

/// Closed (the report's A4): a trade is read of what a transaction made, and not of what its payload says.
/// As found: the indexer wrote a trade from what a transaction SAYS it published, and not from what it made.
/// `chain_apply` holds each state of a payload to an output of the transaction before it writes its file; the trade
/// of the same payload (`trade_of`) is held to nothing. A bid spent by its key (`bid cancel`: its owner's own, with no
/// position handed over) that carries in its payload the states of a fill (the bid again with fewer units, and an
/// position in the bidder's hands) is read as a trade: a line of `trades.jsonl` at the bid's price, a candle.
/// Here the payload is the one of a real fill of 5 units, moved to the transaction of a cancel. The same with an
/// offer and its position spent together (no payload at all reads as a whole take at the offer's price).
#[test]
fn t22_a1_a_bid_spent_by_its_key_with_the_payload_of_a_fill_is_no_trade() {
    let mut h = H::new("t22a1");
    let w = world(&mut h, "a1");
    let (me, exec, _watch) = w.funders.clone();
    let script = |h: &H, name: &str| h.obj(&w.lib_dir, &format!("script-{name}"), 33_050);
    let coin = |h: &H, name: &str, daa: u64| -> String {
        let p = h.p(&format!("funding-a1-{name}.json"));
        std::fs::write(&p, serde_json::to_string(&json!([{ "txid": format!("{:064x}", 0x5eed_d000u64 + daa), "index": 0, "amount": 100_000u64 * 100_000_000, "daa": daa }])).unwrap()).unwrap();
        p
    };
    // The real fill of 5 units: its payload says the bid again with 10 units and the position (5 units) in the bidder's hands.
    let outd = h.p("out-fill");
    h.ok(&["bid", "hit", "--position", &w.position1, "--bid", &w.bid, "--units", "5", "--script", &script(&h, "KpfBidHitPart"), "--funder", &me, "--funding", &coin(&h, "fill", 70_000), "--out-dir", &outd]);
    let fill_tx = tx_file(&format!("{outd}/dry-run"));
    // The bid spent by its owner's key: a cancel, which hands no position over.
    let (off_dir, _) = h.build(&exec, &["bid", "cancel", "--bid", &w.bid, "--script", &script(&h, "KpfBidCancel")]);
    let mut forged = read(&tx_file(&off_dir));
    let payload = read(&fill_tx)["transaction"]["payload"].clone();
    assert!(payload.as_str().is_some_and(|p| p.len() > 20), "the fill publishes its states: {payload}");
    assert_eq!(forged["transaction"]["payload"], json!(""), "the cancel publishes nothing");
    forged["transaction"]["payload"] = payload;
    let forged_path = h.p("forged-tx.json");
    std::fs::write(&forged_path, serde_json::to_string(&forged).unwrap()).unwrap();
    // An indexer that has the bid's file reads the cancel as the chain gives it.
    let seen = h.p("seen");
    std::fs::create_dir_all(&seen).unwrap();
    std::fs::copy(&w.bid, format!("{seen}/bid.json")).unwrap();
    let out = h.ok(&["registry", "read", "--tx", &forged_path, "--dir", &seen, "--lib", &w.genesis, "--registry", &w.registry, "--daa", "70010"]);
    // (No file of the position or of the bid again is written: no output of the cancel has their scripts. The trade is.)
    assert_eq!(out.matches("written:").count(), 0, "{out}");
    assert!(!out.contains("trade:"), "no trade is read from a cancel: {out}");
    assert!(!std::path::Path::new(&format!("{seen}/trades.jsonl")).exists(), "no line of a trade nobody made");
    // (The control: the fill itself, read the same way, is the trade.)
    let seen2 = h.p("seen2");
    std::fs::create_dir_all(&seen2).unwrap();
    std::fs::copy(&w.bid, format!("{seen2}/bid.json")).unwrap();
    let real = h.ok(&["registry", "read", "--tx", &fill_tx, "--dir", &seen2, "--lib", &w.genesis, "--registry", &w.registry, "--daa", "70010"]);
    assert!(real.contains("trade: sell 5 unit(s) at 12 KAS a unit (part)"), "{real}");
    let charts = h.p("charts");
    let out = h.ok(&["market", "candles", "--dir", &seen, "--market", &w.market, "--now-daa", "70010", "--now-ms", "1700000000000", "--out", &charts]);
    assert!(out.contains("0 trade(s) of the market"), "no candle of a trade nobody made: {out}");
}

/// Closed (the report's A7 and A5; as found below): a price that is no number states no step and stops nothing
/// else, and a reserve under a statement stops only the notes.
///
/// B1: `exec_keep` reads the round's price inside its walk over the folder (`price(&pa, "price")?` in the arm of an
/// position), and a price that is not a number ends the whole round with `Err`: the files after the first position
/// are not looked at. The file of the price is rewritten by the feed (`tools/feed/xag_kas.py` opens it with "w":
/// truncated, then written), and a loop that reads it between the two reads an empty one. Every statement that
/// stood is left for the next round, which may read the same. Here the position's file is read first (names), and
/// the late statement behind it is not ended; with a price the same round ends it.
///
/// B2: housekeeping that needs no reserve (a late statement, a settled one, a lapse, a step) is stopped for as long
/// as the reserve is under a statement (a call, or the owner's withdrawal): `exec_keep` loads the reserve's file (`aload_at`)
/// before it looks at one position, and a reserve under a statement has no file of a reserve in the folder (the file it
/// had is in `spent/`). `reserve_as_in` then gives back the file it was given, which is spent. Here the loop's
/// first round ends the late statement; the reserve is then called (its file moves to `spent/`, as `chain_apply`
/// does it), and the second round "keeps no house" with the same late statement standing.
#[test]
fn t22_b1_b2_a_price_that_is_no_number_and_a_reserve_under_a_statement_stop_no_round() {
    let mut h = H::new("t22b");
    let w = world(&mut h, "b");
    let (_me, _exec, watch) = w.funders.clone();
    let script = |h: &H, name: &str| h.obj(&w.lib_dir, &format!("script-{name}"), 33_050);
    // The entry statement as it would have landed at 33,300 (late: its time is 33,150).
    let late = h.obj(&std::path::Path::new(&w.entry).parent().unwrap().display().to_string(), "statement", 33_300);
    // ---- B1
    let folder = h.p("b1-folder");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::copy(&w.position1, format!("{folder}/a-position.json")).unwrap();
    std::fs::copy(&w.reserve1, format!("{folder}/m-reserve.json")).unwrap();
    std::fs::copy(&late, format!("{folder}/z-late.json")).unwrap();
    let round = |h: &mut H, price_file: &str, tag: &str| -> String {
        let (fund, out) = (h.funding(100_000), h.p(&format!("b1-{tag}")));
        h.ok(&["executor", "run", "--jobs", "void,liquidate", "--bond-max", "10", "--dir", &folder, "--reserve", &format!("{folder}/m-reserve.json"), "--market", &w.market, "--price-file", price_file, "--rounds", "1", "--now", "41000", "--daa", "41000", "--scripts", &w.lib_dir, "--funder", &watch, "--funding", &fund, "--out-dir", &out])
    };
    let (empty, good) = (h.p("price-empty.txt"), h.p("price-good.txt"));
    std::fs::write(&empty, "").unwrap();
    std::fs::write(&good, "10\n").unwrap();
    let with_price = round(&mut h, &good, "good");
    assert!(with_price.contains("KEPT: statement void"), "the control: with a price the late statement is ended: {with_price}");
    let without = round(&mut h, &empty, "empty");
    assert!(without.contains("KEPT: statement void") && without.contains("no price this round") && !without.contains("keeps no house"), "an empty price file states no step and stops nothing else: {without}");
    // ---- B2
    let (d, _) = h.build(&watch, &["reserve", "call", "--reserve", &w.reserve1, "--prices", "14.5,0,0,0", "--t0", "34000", "--script", &script(&h, "KpfStmtState")]);
    let stated = h.obj(&d, "stated call", 34_010);
    let folder = h.p("b2-folder");
    std::fs::create_dir_all(&format!("{folder}/spent")).unwrap();
    let given = format!("{folder}/shard.json");
    std::fs::copy(&w.reserve1, &given).unwrap();
    std::fs::copy(&late, format!("{folder}/late.json")).unwrap();
    std::fs::copy(&stated, format!("{folder}/call.json")).unwrap();
    let (fund, out) = (h.funding(100_000), h.p("b2-out"));
    let child = Command::new(env!("CARGO_BIN_EXE_kpf")).args(["executor", "run", "--jobs", "void", "--dir", &folder, "--reserve", &given, "--rounds", "2", "--every", "10", "--now", "41000", "--daa", "41000", "--scripts", &w.lib_dir, "--funder", &watch, "--funding", &fund, "--out-dir", &out]).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).spawn().expect("run kpf");
    std::thread::sleep(std::time::Duration::from_secs(4));
    // (What `chain_apply` does when the call's transaction spends the reserve: the file goes to `spent/`.)
    std::fs::rename(&given, format!("{folder}/spent/shard.json")).unwrap();
    let o = child.wait_with_output().unwrap();
    let text = String::from_utf8_lossy(&o.stdout).into_owned();
    assert!(o.status.success(), "{text}\n{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(text.matches("KEPT: statement void").count(), 2, "both rounds end the late statement (dry runs: the folder stands): {text}");
    assert!(!text.contains("the round keeps no house"), "a reserve under a statement stops no housekeeping but its notes: {text}");
}
