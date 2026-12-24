//! A small argument parser (no dependency): `kpf <object> <verb> [--flag value]... [--switch]...` (or a command that
//! stands alone: `kpf buy ...`), and exact decimal amounts.

use std::collections::BTreeMap;

/// Flags that take no value.
const SWITCHES: &[&str] = &[
    "submit", "json", "brief", "priority", "show-secret", "unlist", "help", "example", "no-save", "allow-in-repo", "update",
    "allow-dead-evidence", "accept-untraced", "any-slot", "void-ok", "unchecked", "second-price", "once", "wait", "max", "at-market",
    "private", "lib-unchecked", "registry-unchecked", "market-unchecked", "mutual", "no-rest", "past-expiry", "inputs-unchecked", "from-now",
    "small", "net", "force", "listen", "answer", "from-chain", "post-days", "days", "struck", "day-notes",
];

/// The objects of `kpf <object> <verb>` (docs/NAMING-AUDIT.md 4): the word after one of them is its verb.
pub const OBJECTS: &[&str] = &[
    "position", "leg", "statement", "order", "offer", "bid", "reserve", "executor", "market", "library", "registry", "fees",
    "committee", "member", "price", "charge", "key", "node", "vault", "token", "series", "day", "legacy",
];

thread_local! {
    /// The help's test (`tests/help_cli.rs`): `only` answers whether every option given is one the command takes,
    /// and the command stops there, before it reads a file or sends anything.
    pub static FLAG_CHECK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// What `only` answers in the help's test where every option given is one the command takes.
pub const FLAGS_TAKEN: &str = "(the help's test: every option given is one this command takes)";

/// Whether `--name` takes no value.
pub fn is_switch(name: &str) -> bool {
    SWITCHES.contains(&name) || BILATERAL_SWITCHES.contains(&name) || EITHER_SWITCHES.contains(&name)
}

/// The switches of a reserve on either side (docs/DESIGN-RESERVE-EITHER-SIDE.md, section 9), and of token collateral
/// (`--token-out`: a token position's token leg leaving by its side's withdrawal, docs/DESIGN-TOKEN-LIVE.md, "T3 design").
const EITHER_SWITCHES: &[&str] = &["takes-behind", "coins-only", "shade", "replace", "end", "give-back", "token-out", "agree-merge"];

/// The switches of the bilateral form's commands.
const BILATERAL_SWITCHES: &[&str] = &["past-expiry", "force", "both", "alone", "withdraw-surplus", "market-only", "apart", "reoffer", "no-wait", "rest", "anyone", "ask-counterparty", "cancel", "execute", "no-copies", "whole", "withdraw-first"];

/// Switches of one command alone, where the same name takes a value in others (`book --now DAA`): `position exit --now`
/// (docs/DESIGN-EXIT-ONE.md 2.8: the user's own close, the default way out).
const COMMAND_SWITCHES: &[(&str, &str)] = &[("position exit", "now"), ("position close", "called")];

/// Options whose value may be left out, read as empty where the next word is another option or none follows:
/// `--next-grid` (a feed's log of a futures or token position; none of an option position, whose statement's time is
/// chosen from the node's DAA score: `option_cmds::next_grid`).
const VALUE_OPTIONAL: &[&str] = &["next-grid"];

/// Parsed arguments of one command.
#[derive(Clone, Debug, Default)]
pub struct Args {
    pub command: String,
    flags: BTreeMap<String, Vec<String>>,
    pub positional: Vec<String>,
}

impl Args {
    pub fn parse(argv: &[String]) -> Result<Args, String> {
        let mut a = Args::default();
        let mut it = argv.iter().peekable();
        while let Some(x) = it.next() {
            if let Some(name) = x.strip_prefix("--") {
                if name.is_empty() {
                    a.positional.extend(it.by_ref().cloned());
                    break;
                }
                let (name, inline) = match name.split_once('=') {
                    Some((n, v)) => (n, Some(v.to_string())),
                    None => (name, None),
                };
                if is_switch(name) || COMMAND_SWITCHES.contains(&(a.command.as_str(), name)) {
                    if inline.is_some() {
                        return Err(format!("--{name} takes no value"));
                    }
                    a.flags.entry(name.to_string()).or_default().push(String::new());
                } else if inline.is_none() && VALUE_OPTIONAL.contains(&name) && it.peek().is_none_or(|w| w.starts_with("--")) {
                    a.flags.entry(name.to_string()).or_default().push(String::new());
                } else {
                    let v = match inline {
                        Some(v) => v,
                        None => it.next().cloned().ok_or_else(|| format!("--{name} needs a value"))?,
                    };
                    a.flags.entry(name.to_string()).or_default().push(v);
                }
            } else if a.command.is_empty() {
                a.command = x.clone();
            } else if a.positional.is_empty() && !a.command.contains(' ') && OBJECTS.contains(&a.command.as_str()) {
                // (`kpf <object> <verb>`: the command is both words.)
                a.command = format!("{} {x}", a.command);
            } else {
                a.positional.push(x.clone());
            }
        }
        Ok(a)
    }

    pub fn has(&self, name: &str) -> bool {
        self.flags.contains_key(name)
    }

    /// These arguments with the options named alone (a command that runs another's).
    pub fn with_only(&self, names: &[&str]) -> Args {
        Args { command: self.command.clone(), flags: self.flags.iter().filter(|(k, _)| names.contains(&k.as_str())).map(|(k, v)| (k.clone(), v.clone())).collect(), positional: self.positional.clone() }
    }

    /// Sets a flag to one value (a command that fixes an option of the commands it runs).
    pub fn set(&mut self, name: &str, value: &str) {
        self.flags.insert(name.to_string(), vec![value.to_string()]);
    }

    /// Takes a flag away (a command that runs itself again with another).
    pub fn unset(&mut self, name: &str) {
        self.flags.remove(name);
    }

    /// One more value of a flag that is given several times.
    pub fn add(&mut self, name: &str, value: &str) {
        self.flags.entry(name.to_string()).or_default().push(value.to_string());
    }

    pub fn get(&self, name: &str) -> Option<&str> {
        self.flags.get(name).and_then(|v| v.last()).map(|s| s.as_str())
    }

    pub fn all(&self, name: &str) -> Vec<&str> {
        self.flags.get(name).map(|v| v.iter().map(|s| s.as_str()).collect()).unwrap_or_default()
    }

    pub fn need(&self, name: &str) -> Result<&str, String> {
        self.get(name).ok_or_else(|| format!("--{name} is required"))
    }

    /// Rejects flags the command does not know (typos must not be ignored when money is involved).
    pub fn only(&self, allowed: &[&str]) -> Result<(), String> {
        for k in self.flags.keys() {
            if !allowed.contains(&k.as_str()) && !COMMON.contains(&k.as_str()) {
                return Err(format!("unknown option --{k} for `{}`", self.command));
            }
        }
        if FLAG_CHECK.with(|c| c.get()) {
            return Err(FLAGS_TAKEN.into());
        }
        Ok(())
    }
}

/// Options every command accepts.
const COMMON: &[&str] = &["help", "network"];

/// Whether `unit` is a power of ten (1, 10, 100, ...): then amounts are decimals with log10(unit) places.
pub fn is_pow10(unit: i64) -> bool {
    let mut u = unit;
    if u <= 0 {
        return false;
    }
    while u % 10 == 0 {
        u /= 10;
    }
    u == 1
}

/// An exact decimal to an integer of `unit` parts per whole, or an integer with the suffix `s` (sompi or base units,
/// no scaling). `"1.5"` with unit 10^8 is 150000000; `"150000000s"` is itself. Any `unit` > 0 works exactly (review 3
/// T2, DESIGN 4.5c): the value is `whole * unit + frac * unit / 10^digits`, and a decimal that is not a whole number of
/// parts (`"0.3"` of a unit of 5) is refused instead of rounded. A unit that is a power of ten keeps the rule "at most
/// log10(unit) decimal places".
pub fn parse_amount(s: &str, unit: i64) -> Result<i64, String> {
    let t = s.trim();
    if let Some(raw) = t.strip_suffix('s') {
        return raw.trim().parse::<i64>().map_err(|_| format!("`{s}` is not an integer amount"));
    }
    if unit <= 0 {
        return Err(format!("the unit {unit} is not positive"));
    }
    let (neg, t) = match t.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, t),
    };
    let (whole, frac) = match t.split_once('.') {
        Some((w, f)) => (w, f),
        None => (t, ""),
    };
    if whole.is_empty() && frac.is_empty() || !whole.chars().all(|c| c.is_ascii_digit()) || !frac.chars().all(|c| c.is_ascii_digit()) {
        return Err(format!("`{s}` is not a decimal number"));
    }
    let frac = frac.trim_end_matches('0');
    if frac.len() > 18 {
        return Err(format!("`{s}` has more than 18 decimal places; use the `s` suffix for exact integers"));
    }
    let w: i128 = if whole.is_empty() { 0 } else { whole.parse().map_err(|_| format!("`{s}` is too large"))? };
    let f: i128 = if frac.is_empty() { 0 } else { frac.parse().map_err(|_| format!("`{s}` is too large"))? };
    let den = 10i128.pow(frac.len() as u32);
    let parts = f * unit as i128;
    if parts % den != 0 {
        return Err(if is_pow10(unit) {
            format!("`{s}` has more than {} decimal places (unit 1/{unit}); use the `s` suffix for exact integers", (unit as f64).log10().round() as usize)
        } else {
            format!("`{s}` is not a whole number of base units: a whole token is {unit} base units, so the fraction must be a multiple of 1/{unit}; use the `s` suffix for exact base units")
        });
    }
    let v = w.checked_mul(unit as i128).and_then(|x| x.checked_add(parts / den)).ok_or_else(|| format!("`{s}` is too large"))?;
    let v = i64::try_from(v).map_err(|_| format!("`{s}` is too large"))?;
    Ok(if neg { -v } else { v })
}

/// KAS (decimal, 10^8 sompi) or sompi with the `s` suffix.
pub fn kas(s: &str) -> Result<i64, String> {
    parse_amount(s, 100_000_000)
}

/// Formats sompi as KAS with up to 8 decimals, trailing zeros trimmed.
pub fn fmt_kas(v: i128) -> String {
    fmt_units(v, 100_000_000)
}

/// Formats an integer of `unit` parts per whole, exactly (review 3 T2). A power-of-ten unit prints a decimal with
/// trailing zeros trimmed. Any other unit prints the exact decimal when the fraction has one (`500000` of 400,000 is
/// `"1.25"`), else the whole part and the exact fraction (`4` of 3 is `"1 1/3"`).
pub fn fmt_units(v: i128, unit: i128) -> String {
    let neg = v < 0;
    let a = v.unsigned_abs() as i128;
    if unit <= 0 {
        return format!("{v} (unit {unit})");
    }
    let (w, f) = (a / unit, a % unit);
    let s = if is_pow10(unit.min(i64::MAX as i128) as i64) {
        let digits = (unit as f64).log10().round() as usize;
        let mut s = if digits == 0 { format!("{w}") } else { format!("{w}.{f:0digits$}") };
        if s.contains('.') {
            s = s.trim_end_matches('0').trim_end_matches('.').to_string();
        }
        s
    } else if f == 0 {
        format!("{w}")
    } else {
        // f / unit has a finite decimal iff the reduced denominator has no prime factor but 2 and 5.
        let g = gcd(f, unit);
        let (mut num, den) = (f / g, unit / g);
        let mut d = den;
        for p in [2, 5] {
            while d % p == 0 {
                d /= p;
            }
        }
        if d == 1 {
            let mut digits = String::new();
            while num != 0 && digits.len() < 40 {
                num *= 10;
                digits.push(char::from(b'0' + (num / den) as u8));
                num %= den;
            }
            format!("{w}.{digits}")
        } else {
            format!("{w} {}/{}", f / g, den)
        }
    };
    if neg {
        format!("-{s}")
    } else {
        s
    }
}

fn gcd(a: i128, b: i128) -> i128 {
    if b == 0 {
        a
    } else {
        gcd(b, a % b)
    }
}

/// The words of one line of `shell`: blanks part them, and a pair of double quotes holds blanks (a path with one).
pub fn words(line: &str) -> Result<Vec<String>, String> {
    let (mut out, mut cur, mut open, mut any) = (Vec::new(), String::new(), false, false);
    for c in line.chars() {
        match c {
            '"' => {
                open = !open;
                any = true;
            }
            c if c.is_whitespace() && !open => {
                if any {
                    out.push(std::mem::take(&mut cur));
                    any = false;
                }
            }
            c => {
                cur.push(c);
                any = true;
            }
        }
    }
    if open {
        return Err("a double quote is not closed".into());
    }
    if any {
        out.push(cur);
    }
    Ok(out)
}

/// A line's words with those every line is given (`with`): each option of `with`, its values with it, that the line
/// does not say itself.
pub fn given(line: &[String], with: &[String]) -> Vec<String> {
    let name = |w: &str| w.strip_prefix("--").map(|n| n.split('=').next().unwrap_or(n).to_string());
    let said: Vec<String> = line.iter().filter_map(|w| name(w)).collect();
    let mut out = line.to_vec();
    let mut keep = false;
    for w in with {
        if let Some(n) = name(w) {
            keep = !said.contains(&n);
        }
        if keep {
            out.push(w.clone());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_line_of_a_shell_is_parted_into_words_and_given_what_it_does_not_say() {
        let w = |s: &str| super::words(s).unwrap();
        assert_eq!(w("  position deposit --position \"a b/c.json\"  --amount 0.3 "), ["position", "deposit", "--position", "a b/c.json", "--amount", "0.3"]);
        assert_eq!(w("x \"\" y"), ["x", "", "y"]);
        assert!(w("").is_empty());
        assert!(super::words("x \"y").is_err());
        let with = w("--node ws://h:1 --network testnet-10 --submit --out-dir d");
        assert_eq!(super::given(&w("node daa"), &with), w("node daa --node ws://h:1 --network testnet-10 --submit --out-dir d"));
        assert_eq!(super::given(&w("buy --out-dir e --node=ws://k:2"), &with), w("buy --out-dir e --node=ws://k:2 --network testnet-10 --submit"));
        assert_eq!(super::given(&w("node daa"), &[]), w("node daa"));
    }

    use super::*;

    fn p(v: &[&str]) -> Result<Args, String> {
        Args::parse(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn flags_switches_and_positionals() {
        let a = p(&["open", "--long", "a.json", "--submit", "--key=k1", "--key", "k2", "x"]).unwrap();
        assert_eq!(a.command, "open");
        assert_eq!(a.get("long"), Some("a.json"));
        assert!(a.has("submit"));
        assert_eq!(a.all("key"), vec!["k1", "k2"]);
        assert_eq!(a.positional, vec!["x"]);
        assert!(p(&["open", "--long"]).is_err());
        assert!(a.only(&["long", "submit", "key"]).is_ok());
        assert!(a.only(&["long"]).is_err());
    }

    /// `--next-grid` takes a feed's log, or nothing where another option or the end follows (an option position's).
    #[test]
    fn the_next_grid_takes_a_log_or_nothing() {
        let a = p(&["position", "close", "--next-grid", "--node", "ws://h:1", "--submit"]).unwrap();
        assert_eq!((a.get("next-grid"), a.get("node"), a.has("submit")), (Some(""), Some("ws://h:1"), true));
        assert_eq!(p(&["position", "close", "--next-grid"]).unwrap().get("next-grid"), Some(""));
        assert_eq!(p(&["position", "close", "--next-grid", "feed.jsonl", "--node", "ws://h:1"]).unwrap().get("next-grid"), Some("feed.jsonl"));
        assert_eq!(p(&["position", "close", "--next-grid=a.jsonl,b.jsonl"]).unwrap().get("next-grid"), Some("a.jsonl,b.jsonl"));
        // (Any other option still needs its value.)
        assert!(p(&["position", "close", "--t0", "--node", "ws://h:1"]).is_ok_and(|a| a.get("t0") == Some("--node")));
        assert!(p(&["position", "close", "--t0"]).is_err());
    }

    #[test]
    fn decimals_are_exact() {
        assert_eq!(kas("1.5").unwrap(), 150_000_000);
        assert_eq!(kas("0.00000001").unwrap(), 1);
        assert_eq!(kas("12").unwrap(), 1_200_000_000);
        assert_eq!(kas("150000000s").unwrap(), 150_000_000);
        assert_eq!(parse_amount("1000.5", 1_000_000).unwrap(), 1_000_500_000);
        assert!(kas("0.000000001").is_err());
        assert!(kas("1.2.3").is_err());
        assert!(kas("abc").is_err());
        assert!(kas("").is_err());
        assert!(kas("99999999999999999999").is_err());
        assert_eq!(fmt_kas(150_000_000), "1.5");
        assert_eq!(fmt_kas(100_000_000), "1");
        assert_eq!(fmt_kas(-1), "-0.00000001");
        assert_eq!(fmt_units(1_000_500_000, 1_000_000), "1000.5");
    }
}
