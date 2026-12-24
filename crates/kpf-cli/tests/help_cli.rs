//! The help held to the dispatcher (docs/NAMING-AUDIT.md 3.6 and 5.4): every command the help names is dispatched,
//! every dispatched command is in the help, and every flag a command's lines of the help name is one the parser
//! takes for that command. Of the one help (its part of both forms and its part of the bilateral form's flags, held to
//! one list) and of the earlier families' (`kpf legacy help`).
//!
//! How a flag is held to its command: the command is run in this process with every flag its lines name (a value
//! `1` for each that takes one) while `args::FLAG_CHECK` is set; the parser's `only` then answers `FLAGS_TAKEN`
//! where every one of them is the command's, or names the one that is not, and the command stops there. A command
//! of both forms is run as the form of the help it is in (`FORM_HINT`), in place of reading a file. Text in
//! backquotes (another command's words) is not read for flags.

use kpf_cli::args::{self, FLAGS_TAKEN, FLAG_CHECK};
use kpf_cli::{Form, FORM_HINT};
use std::collections::BTreeSet;

/// One entry of a help: the commands its first line names and the flags of all its lines.
#[derive(Debug)]
struct Entry {
    commands: Vec<String>,
    flags: BTreeSet<String>,
    /// The value the help writes after a flag where it is a word of its own (`--form bilateral`): the command is run
    /// with it, since it may choose what runs.
    words: std::collections::BTreeMap<String, String>,
    line: String,
}

/// The entries of a help text. An entry begins on a line of two spaces and a lower-case letter; a line that
/// begins with more spaces goes on with it; a line of two spaces and `(` or a capital is a note, and a line that
/// begins with no space a heading: neither is an entry, and what goes on after them is not.
fn entries(help: &str, legacy: bool) -> Vec<Entry> {
    let mut out: Vec<Entry> = vec![];
    let mut open = false;
    for line in help.lines() {
        let entry = line.starts_with("  ") && line[2..].starts_with(|c: char| c.is_ascii_lowercase());
        if entry {
            let words: Vec<&str> = line.split_whitespace().collect();
            let mut commands = vec![];
            let mut i = 0;
            loop {
                let w = words[i];
                if !legacy && args::OBJECTS.contains(&w) && w != "legacy" {
                    commands.push(format!("{w} {}", words[i + 1]));
                    i += 2;
                } else {
                    commands.push(w.to_string());
                    i += 1;
                }
                if words.get(i) == Some(&"|") && words.get(i + 1).is_some_and(|x| !x.starts_with('-')) {
                    i += 1;
                    continue;
                }
                break;
            }
            out.push(Entry { commands, flags: BTreeSet::new(), words: Default::default(), line: line.to_string() });
            open = true;
        } else if !line.starts_with("   ") {
            open = false;
        }
        if open && (entry || line.starts_with("   ")) {
            let e = out.last_mut().unwrap();
            for (k, part) in line.split('`').enumerate() {
                if k % 2 == 1 {
                    continue;
                }
                let ws: Vec<&str> = part.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '|')).collect();
                for (j, w) in ws.iter().enumerate() {
                    if let Some(f) = w.strip_prefix("--") {
                        if !f.is_empty() && f.starts_with(|c: char| c.is_ascii_lowercase()) {
                            let f = f.trim_end_matches('-').to_string();
                            if let Some(v) = ws.get(j + 1).filter(|v| !v.is_empty() && v.chars().all(|c| c.is_ascii_lowercase())) {
                                e.words.insert(f.clone(), v.to_string());
                            }
                            e.flags.insert(f);
                        }
                    }
                }
            }
        }
    }
    out
}

/// What the command answers to every flag of its entry, under the flag check.
fn check(words: &[&str], e: &Entry, form: Option<Form>) -> Result<(), String> {
    let mut argv: Vec<String> = words.iter().map(|w| w.to_string()).collect();
    for f in &e.flags {
        argv.push(format!("--{f}"));
        if !args::is_switch(f) {
            argv.push(e.words.get(f).cloned().unwrap_or_else(|| "1".into()));
        }
    }
    FLAG_CHECK.with(|c| c.set(true));
    FORM_HINT.with(|c| c.set(form));
    let r = kpf_cli::run(&argv);
    FLAG_CHECK.with(|c| c.set(false));
    FORM_HINT.with(|c| c.set(None));
    match r {
        Err(x) if x == FLAGS_TAKEN => Ok(()),
        Err(x) => Err(format!("`kpf {}`: {x}", argv.join(" "))),
        Ok(()) => Err(format!("`kpf {}` ran without asking its flags", argv.join(" "))),
    }
}

fn hold(help: &str, list: &[&str], form: Option<Form>, prefix: &[&str], legacy: bool, skip: &[&str]) -> Vec<String> {
    let mut wrong = vec![];
    let es = entries(help, legacy);
    let named: BTreeSet<String> = es.iter().flat_map(|e| e.commands.clone()).filter(|c| !skip.contains(&c.as_str())).collect();
    let listed: BTreeSet<String> = list.iter().map(|c| c.to_string()).filter(|c| !skip.contains(&c.as_str())).collect();
    for c in named.difference(&listed) {
        wrong.push(format!("the help names `{c}`, which is not dispatched"));
    }
    for c in listed.difference(&named) {
        wrong.push(format!("`{c}` is dispatched and not in the help"));
    }
    for e in &es {
        for c in &e.commands {
            if skip.contains(&c.as_str()) {
                continue;
            }
            let mut words: Vec<&str> = prefix.to_vec();
            words.extend(c.split(' '));
            if let Err(x) = check(&words, e, form) {
                wrong.push(format!("{x}\n    (help: {})", e.line.trim()));
            }
        }
    }
    wrong
}

#[test]
fn the_help_names_every_command_dispatched_and_only_flags_the_parser_takes() {
    // (One help in two parts, one list: every command of the list is named by one part or the other, and each part's
    // entries are run as the form of that part.)
    let skip = ["help", "shell", "legacy"];
    let named: BTreeSet<String> = [kpf_cli::HELP, kpf_cli::bilateral_cmds::HELP, kpf_cli::token_cmds::HELP, kpf_cli::option_cmds::HELP, kpf_cli::nprice_cmds::HELP].iter().flat_map(|h| entries(h, false)).flat_map(|e| e.commands).filter(|c| !skip.contains(&c.as_str())).collect();
    let listed: BTreeSet<String> = kpf_cli::COMMANDS.iter().map(|c| c.to_string()).filter(|c| !skip.contains(&c.as_str())).collect();
    let mut wrong: Vec<String> = named.difference(&listed).map(|c| format!("the help names `{c}`, which is not dispatched")).collect();
    wrong.extend(listed.difference(&named).map(|c| format!("`{c}` is dispatched and not in the help")));
    // (Both parts are run as the live kinds: the 171-byte family's form, which the main part was run as before 7 December
    // 2026, is refused, `the_171_family_is_refused_in_one_line`.)
    for (help, form) in [(kpf_cli::HELP, Form::Bilateral), (kpf_cli::bilateral_cmds::HELP, Form::Bilateral), (kpf_cli::token_cmds::HELP, Form::Bilateral), (kpf_cli::option_cmds::HELP, Form::Bilateral), (kpf_cli::nprice_cmds::HELP, Form::Bilateral)] {
        let mine: Vec<&str> = entries(help, false).into_iter().flat_map(|e| e.commands).map(|c| &*Box::leak(c.into_boxed_str())).collect();
        wrong.extend(hold(help, &mine, Some(form), &[], false, &skip));
    }
    assert!(wrong.is_empty(), "{} disagreement(s) of the help and the dispatcher:\n{}", wrong.len(), wrong.join("\n"));
}

/// docs/DESIGN-SWITCHES.md, Part A: no build leaves the bilateral form out. Its commands are in the one list and run.
#[test]
fn every_build_has_both_forms() {
    for c in ["order place", "order match", "order cancel", "order refund", "offer refund"] {
        assert!(kpf_cli::COMMANDS.contains(&c), "`{c}` is not in the one list");
    }
    let r = kpf_cli::run(&["order".to_string(), "match".to_string(), "--long".to_string(), "no-such-file.json".to_string()]);
    assert!(r.as_ref().is_err_and(|x| !x.contains("unknown command")), "`order match` is not dispatched: {r:?}");
}

#[test]
fn the_legacy_help_names_every_legacy_command_and_only_flags_the_parser_takes() {
    let wrong = hold(kpf_cli::LEGACY_HELP, kpf_cli::LEGACY_COMMANDS, None, &["legacy"], true, &[]);
    assert!(wrong.is_empty(), "{} disagreement(s) of the legacy help and its dispatcher:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn no_old_name_of_a_command_is_dispatched() {
    // (The founder's word of 22 November: no alias of an old name is kept.)
    for old in ["acct-add", "two-order", "stated-settle", "shard-open", "exec-accounts", "c-market", "keygen", "meet", "lib-create", "acct-show", "cosign"] {
        let r = kpf_cli::run(&[old.to_string()]);
        assert!(r.as_ref().is_err_and(|x| x.contains("unknown command")), "`{old}` still answers: {r:?}");
    }
    assert!(kpf_cli::run(&["position".to_string()]).is_err_and(|x| x.contains("needs a verb")));
}

/// The founder's decision of 7 December 2026: the 171-byte family moved to contracts/legacy/. Each of its own commands,
/// and every command given a file or a flag of it (here the help's form of it, `FORM_HINT`, in place of a file), answers
/// one REFUSED line that names contracts/legacy/ and the decision; the live kinds' commands are dispatched as before.
#[test]
fn the_171_family_is_refused_in_one_line() {
    let said = |r: Result<(), String>, what: &str| {
        let x = r.expect_err(what);
        assert!(x.starts_with("REFUSED: ") && x.contains("171-byte family") && x.contains("contracts/legacy/") && x.contains("7 December 2026") && !x.contains('\n'), "{what}: {x}");
    };
    let run = |w: &[&str]| kpf_cli::run(&w.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    // (Review IR10-7: `library copy`, `library check` and `library status` serve the library of the live forms.)
    assert_eq!(kpf_cli::REFUSED_171.len(), 28);
    for c in kpf_cli::REFUSED_171 {
        assert!(!kpf_cli::COMMANDS.contains(c), "`{c}` is in the live list");
        let words: Vec<&str> = c.split(' ').collect();
        said(run(&words), c);
    }
    // (A file of the family: the form a file is read as, given by the hint.)
    FORM_HINT.with(|h| h.set(Some(Form::ReserveBacked)));
    for (c, flag) in [("show", "object"), ("position deposit", "position"), ("position withdraw", "position"), ("position close", "position"), ("position liquidate", "position"), ("position hand-over", "position"), ("position merge", "position"), ("leg net", "position"), ("statement apply", "statement"), ("statement dispute", "statement"), ("statement answer", "statement"), ("statement lapse", "statement"), ("statement void", "statement"), ("statement dismiss", "statement"), ("statement kill", "statement"), ("offer place", "position"), ("offer take", "offer"), ("offer cancel", "offer"), ("key sign", "tx")] {
        let mut words: Vec<&str> = c.split(' ').collect();
        words.extend([&*format!("--{flag}").leak(), "no-such-file.json"]);
        said(run(&words), c);
    }
    FORM_HINT.with(|h| h.set(None));
    // (A reserve's command is given a file that is read and is of no form of 249 bytes: here one of no kind. Live run
    // 54, its second finding: a file not read is said so, not taken for the family's.)
    let other = std::env::temp_dir().join(format!("kpf-help-171-{}.json", std::process::id()));
    std::fs::write(&other, "{\"format\": \"kpf-object/1\"}").unwrap();
    let other = other.display().to_string();
    for w in [
        &["reserve", "deposit", "--reserve", &other, "--amount", "1"][..],
        &["reserve", "withdraw", "--reserve", &other],
        &["reserve", "apply-note", "--note", &other, "--reserve", &other],
        &["reserve", "back", "--reserve", &other],
    ] {
        said(run(w), &w.join(" "));
        let gone: Vec<&str> = w.iter().map(|x| if *x == other { "no-such-file.json" } else { x }).collect();
        let x = run(&gone).expect_err("no such file");
        assert!(x.starts_with("REFUSED: ") && x.contains("is not read") && x.contains("newest file") && !x.contains("171-byte family"), "{}: {x}", gone.join(" "));
    }
    // (A flag of the family.)
    for w in [
        &["buy", "--reserve", "no-such-file.json", "--market", "m.json", "--units", "1", "--price", "1"][..],
        &["sell", "--reserve", "no-such-file.json"],
        &["book", "--reserve", "no-such-file.json", "--dir", ".", "--market", "m.json"],
        &["book", "--form", "reserve-backed", "--dir", ".", "--market", "m.json"],
        &["library", "create"],
        &["reserve", "open", "--market", "m.json", "--held", "10"],
        &["executor", "run", "--reserve", "no-such-file.json", "--dir", "."],
        &["price", "write", "--statement", "no-such-file.json"],
        // (With flags of the family's own that no live command takes: still the one line.)
        &["buy", "--reserve", "no-such-file.json", "--into", "mine.json", "--pay-max", "5"],
        &["reserve", "open", "--market1", "m.json", "--lib", "g.json", "--dispute-period", "600"],
        &["reserve", "apply-note", "--reserve", &other, "--ledger-note", "n.json"],
        &["reserve", "withdraw", "--reserve", &other, "--prices", "p.json", "--t0", "6500"],
        &["executor", "run", "--reserve", "no-such-file.json", "--jobs", "all", "--take-max", "5"],
    ] {
        // (The feature `legacy` keeps `price write --statement` for the 171 family's tests: it is not refused there.)
        if cfg!(feature = "legacy") && w.starts_with(&["price", "write", "--statement"]) {
            continue;
        }
        said(run(w), &w.join(" "));
    }
    let _ = std::fs::remove_file(&other);
    // (The live kinds are not refused: a bilateral library is made, an order of tag 32 is placed; here each stops at a
    // file it is not given.)
    for w in [&["library", "create", "--form", "bilateral"][..], &["order", "place", "--lib-unchecked", "--reserve", "no-such-file.json"]] {
        let r = run(w);
        assert!(r.as_ref().is_err_and(|x| !x.contains("171-byte family")), "{}: {r:?}", w.join(" "));
    }
}
