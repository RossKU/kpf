//! Review T27 (the command line): the loop over a leaving (docs/ARCHITECTURE-CLEARING.md 15.21, L6). A module of
//! `clearing_cli.rs` (whose helpers it uses), as `auditT26_orders.rs` is: every test file of this crate is listed in its
//! Cargo.toml (`autotests = false`), so this one runs only where `clearing_cli.rs` has `#[path = "auditT27_cli.rs"] mod
//! audit_t27;` beside the others: `cargo test -p kpf-cli --test clearing_cli t27_`.
//!
//! A test that passes pins what was read to be right. A test marked `#[ignore = "T27-n ..."]` states what the command
//! should do and does not.

use super::*;

/// A reserve of 50 KAS, a position of 25 KAS entered long (10 units from 10) and settled; two anchors.
struct W {
    market: String,
    lib_dir: String,
    me: String,
    watch: String,
    reserve1: String,
    position_dir: String,
}

fn world(h: &mut H) -> W {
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
    let (bd, _) = h.build(&funder, &["registry", "create", "--lib", &genesis, "--copies", "2"]);
    let (registry, anchors) = (tx_file(&bd), h.objs(&bd, "anchor", 33_060));
    let script = |h: &H, name: &str| h.obj(&lib_dir, &format!("script-{name}"), 33_050);
    let (d, out) = h.build(&exec, &["reserve", "open", "--lib", &genesis, "--anchor", &anchors[0], "--script", &script(h, "KpfResOpen"), "--registry", &registry, "--market1", &market, "--held", "50", "--dispute-period", "600"]);
    let reserve0 = h.obj(&d, "reserve", 33_100);
    let seed = out.split("seed ").nth(1).and_then(|s| s.get(..64)).expect("the reserve's seed").to_string();
    let (d, _) = h.build(&me, &["position", "open", "--reserve", &reserve0, "--anchor", &anchors[1], "--script", &script(h, "KpfBackedOpen"), "--registry", &registry, "--seed", &seed, "--market1", &market, "--key", &exec, "--a", &me, "--b", &exec, "--a-margin", "20", "--dispute-period", "600"]);
    let position0 = h.obj(&d, "reserve-backed position", 33_110);
    let fund = h.p("funding-entry.json");
    std::fs::write(&fund, serde_json::to_string(&json!([{ "txid": format!("{:064x}", 0x5eed_ffffu64), "index": 0, "amount": 100_000u64 * 100_000_000, "daa": 33_155 }])).unwrap()).unwrap();
    let outd = h.p("out-entry");
    h.ok(&["leg", "open", "--position", &position0, "--reserve", &reserve0, "--seed", &seed, "--market", &market, "--direction", "long", "--units", "10", "--price", "10", "--more", "5", "--t0", "33150", "--script", &script(h, "KpfBackedOpenLeg"), "--key", &exec, "--funder", &me, "--funding", &fund, "--out-dir", &outd]);
    let d = format!("{outd}/dry-run");
    let (entry, reserve1) = (h.obj(&d, "statement", 33_160), h.obj(&d, "reserve", 33_160));
    let (d, _) = h.build(&watch, &["statement", "apply", "--statement", &entry, "--script", &script(h, "KpfStmtApply"), "--daa", "33300"]);
    W { market, lib_dir, me, watch, reserve1, position_dir: d }
}

/// A round of the Executor's loop over a folder that holds `files`: `--do what`, the chain's time `now` and the
/// price 10; what it printed and the out-dir of its dry run.
fn round(h: &mut H, w: &W, files: &[&str], what: &str, now: &str, extra: &[&str]) -> (String, String) {
    h.n += 1;
    let folder = h.p(&format!("xdir{}", h.n));
    std::fs::create_dir_all(&folder).unwrap();
    for f in files {
        std::fs::copy(f, std::path::Path::new(&folder).join(std::path::Path::new(f).file_name().unwrap())).unwrap();
    }
    let (fund, out) = (h.funding(100_000), h.p(&format!("keep{}", h.n)));
    let mut args = vec!["executor", "run", "--jobs", what, "--bond-max", "10", "--dir", &folder, "--reserve", &w.reserve1, "--market", &w.market, "--price", "10", "--rounds", "1", "--now", now, "--daa", now, "--scripts", &w.lib_dir, "--funder", &w.watch, "--funding", &fund, "--out-dir", &out];
    args.extend_from_slice(extra);
    let text = h.ok(&args);
    (text, format!("{out}/dry-run"))
}

/// A leaving stated at the entry price (the leg 1, at 10, time 40,100, landed 40,110), applied by the loop at 40,800 (step
/// 1: after a dispute period of 600): the note file (landed 40,810) and the folder of the reserve's file, re-stamped.
fn leaving_applied(h: &mut H, w: &W) -> (String, String) {
    let change = h.obj(&w.lib_dir, "script-KpfStmtState", 33_050);
    let position1 = h.obj(&w.position_dir, "reserve-backed position", 40_000);
    let (ld, _) = h.build(&w.me, &["leg", "close", "--position", &position1, "--leg", "1", "--prices", "10", "--t0", "40100", "--script", &change]);
    let leaving = h.obj(&ld, "statement", 40_110);
    // Before its dispute period is over the loop does nothing; with `--jobs notes` alone it does not apply it either.
    let (out, _) = round(h, w, &[&leaving, &w.reserve1], "apply,notes", "40130", &[]);
    assert!(!out.contains("KEPT"), "the statement stood 20 of its 600: {out}");
    let (out, _) = round(h, w, &[&leaving, &w.reserve1], "apply,notes", "40700", &[]);
    assert!(!out.contains("KEPT"), "the statement stood 590 of its 600: {out}");
    let (out, _) = round(h, w, &[&leaving, &w.reserve1], "notes", "40800", &[]);
    assert!(!out.contains("KEPT"), "`--jobs notes` alone applies no statement: {out}");
    // Applied: the position without the leg and the note that it left, the user paid the bond less the 5 KAS.
    let (out, d) = round(h, w, &[&leaving, &w.reserve1], "apply,notes", "40800", &[]);
    assert!(out.contains("KEPT: statement apply") && !out.contains("KEPT: reserve apply-note"), "the statement is applied, and the note does not exist yet: {out}");
    let user_has = paid(&d, &w.me);
    assert!(user_has < 5 * KAS, "the user has the bond less the 5 KAS the note holds for it: {user_has}");
    let note_value = 5 * KAS + 20_000_000;
    assert!(outputs(&read(&tx_file(&d))).iter().any(|o| o["value"].as_u64() == Some(note_value)), "the note holds 5.2 KAS");
    let note = h.obj(&d, "ledger note that legs left", 40_810);
    let reserve = h.obj(&std::path::Path::new(&w.reserve1).parent().unwrap().display().to_string(), "reserve", 40_810);
    (note, reserve)
}

/// L6 (docs 15.21, "the loop over a leaving at the command line"). A leaving stated at the entry price: the loop applies
/// it once it stood its dispute period (`settle`), only where `--do` says so, and not before; it writes the position
/// without the leg and a note of 5.2 KAS (0.2 and the 5 of the statement's bond), and the user has the bond less the
/// 5 KAS. The note applied to the reserve (`reserve apply-note`; the loop's own `notes` act is T27-1, below) pays the user those
/// 5 KAS. A loop that was not asked for notes applies none.
#[test]
fn t27_l6_the_loop_applies_a_leaving_and_its_note_pays_the_user_the_5_kas() {
    let mut h = H::new("t27leave");
    let w = world(&mut h);
    let (note, reserve) = leaving_applied(&mut h, &w);
    // A loop that was not asked for notes applies none of them.
    let (out, _) = round(&mut h, &w, &[&note, &reserve], "apply,void,liquidate", "40900", &[]);
    assert!(!out.contains("KEPT"), "a loop that was not asked for notes applies none: {out}");
    // The note applied: the user has the 5 KAS the note held for it (and what the reserve pays, which is nothing at the
    // entry price).
    let left = h.obj(&w.lib_dir, "script-KpfResApplyLeft", 33_050);
    let (d, _) = h.build(&w.watch, &["reserve", "apply-note", "--reserve", &reserve, "--ledger-note", &note, "--script", &left]);
    assert!(paid(&d, &w.me) >= 5 * KAS, "the note's key is paid the 5 KAS the note held for it: {}", paid(&d, &w.me));
}

/// T27-1 (low; corrected). The loop's `notes` act applied no note without a node: `exec_keep` looked a copy up in
/// `--scripts DIR` for every act but `reserve apply-note`, whose script is one of several by the note's kind and the reserve's
/// form. `reserve apply-note` now takes `--scripts DIR` itself and the loop passes it on.
#[test]
fn t27_1_the_loop_applies_a_note_from_the_scripts_folder_as_it_applies_a_statement() {
    let mut h = H::new("t27notes");
    let w = world(&mut h);
    let (note, reserve) = leaving_applied(&mut h, &w);
    let (out, d) = round(&mut h, &w, &[&note, &reserve], "apply,notes", "40900", &[]);
    assert!(out.contains("KEPT: reserve apply-note"), "T27-1: the loop knows the folder of scripts and applies the note: {out}");
    assert!(paid(&d, &w.me) >= 5 * KAS);
}
