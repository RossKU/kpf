//! The help held to the dispatcher (docs/NAMING-AUDIT.md 3.6 and 5.4): every command the help names is dispatched,
//! every dispatched command is in the help, and every flag a command's lines of the help name is one the parser
//! takes for that command. Of the main help, of the bilateral form's (the build with the feature `bilateral`) and
//! of the earlier families' (`kpf legacy help`).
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
    #[allow(unused_mut)]
    let mut wrong = hold(kpf_cli::HELP, kpf_cli::COMMANDS, Some(Form::ReserveBacked), &[], false, &["help", "shell", "legacy"]);
    #[cfg(feature = "bilateral")]
    {
        let mut list: Vec<&str> = kpf_cli::BILATERAL_COMMANDS.to_vec();
        // (The bilateral help's verbs of both forms are dispatched by the main list.)
        for e in entries(kpf_cli::bilateral_cmds::HELP, false) {
            for c in e.commands {
                let c: &'static str = Box::leak(c.into_boxed_str());
                if kpf_cli::COMMANDS.contains(&c) && !list.contains(&c) {
                    list.push(c);
                }
            }
        }
        wrong.extend(hold(kpf_cli::bilateral_cmds::HELP, &list, Some(Form::Bilateral), &[], false, &[]));
    }
    assert!(wrong.is_empty(), "{} disagreement(s) of the help and the dispatcher:\n{}", wrong.len(), wrong.join("\n"));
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
