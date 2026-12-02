"""Checks the comments of contracts/*.sil against contracts/COMMENTS.md.

  python tools/check-sil-comments.py [--base REF] [--all] [FILE ...]

Without files: every script of `contracts/` (the position family), or with `--all` the thin position
family's 26 in `contracts/legacy/positions/` and the committee's 4 in `contracts/committee/` too.
For each file:
  - rule 7: the code lines (everything but full-line comments and blank lines) are those of the
    file at `--base` (default HEAD), byte for byte;
  - rule 1: no full-line comment is wider than 80 columns;
  - rule 5: the header (the comment lines between the pragma and the contract) is at most 34 lines;
  - rule 3: no date, review id or run id in a comment;
  - rule 2 (a warning): a semicolon, nested parentheses, or a paragraph that does not end a sentence.
Exit code 1 where a rule (not a warning) is broken.
"""
import glob
import os
import re
import subprocess
import sys

POSITIONS_DIR = "contracts/legacy/positions/"
COMMITTEE_DIR = "contracts/committee/"
HEADER_MAX = 34
HISTORY = re.compile(r"\b[Rr]eview\b|\b(19|20)\d\d\b|\b[Rr]ound \d|\blive run\b|\b[A-Z]{1,2}\d{1,3}[a-z]?\b(?!\])")
# Words that look like an id and are not one.
NOT_AN_ID = re.compile(r"^(P2PK|P2SH|UTF8|KCC20|X25519|SHA256|BLAKE2B|[A-Z]\d?)$")


def is_comment(line):
    return line.lstrip().startswith("//")


def code_of(text):
    return [l for l in text.split("\n") if l.strip() != "" and not is_comment(l)]


def base_text(ref, path):
    # A script of the position family or of the committee is also looked for where it was before it moved.
    for p in (path, path.replace(POSITIONS_DIR, "contracts/"), path.replace(COMMITTEE_DIR, "contracts/legacy/")):
        r = subprocess.run(["git", "show", f"{ref}:{p}"], capture_output=True)
        if r.returncode == 0:
            return r.stdout.decode("utf-8")
    return None


# Scripts that kept their name when one script became several (an entry each). What is left of such a script
# is part of what it was: every code line of it is a code line of the base, in the same order.
SPLIT = ("contracts/KpfOfferPlace.sil", "contracts/KpfBidMatch.sil")


def split_of(before, after, path):
    if path not in SPLIT:
        return False
    it = iter(before)
    return all(line in it for line in after)


def check(path, ref):
    errors, warnings = [], []
    text = open(path, encoding="utf-8").read()
    lines = text.split("\n")
    before = base_text(ref, path.replace(os.sep, "/"))
    if before is not None and code_of(before.replace("\r\n", "\n")) != code_of(text) and not split_of(code_of(before.replace("\r\n", "\n")), code_of(text), path.replace(os.sep, "/")):
        a, b = code_of(before.replace("\r\n", "\n")), code_of(text)
        at = next((i for i, (x, y) in enumerate(zip(a, b)) if x != y), min(len(a), len(b)))
        errors.append(f"rule 7: a code line changed (code line {at + 1}: {(b[at] if at < len(b) else '<missing>').strip()[:60]})")
    start = next((i for i, l in enumerate(lines) if l.startswith("contract ")), 0)
    header = [l for l in lines[:start] if is_comment(l)]
    if len(header) > HEADER_MAX:
        errors.append(f"rule 5: the header is {len(header)} lines (at most {HEADER_MAX})")
    if not any(l.startswith("// Entries:") for l in header):
        errors.append("rule 5: the header has no `// Entries:` line")
    para = []
    for i, l in enumerate(lines + [""]):
        if is_comment(l):
            if len(l) > 80:
                errors.append(f"rule 1: line {i + 1} is {len(l)} columns")
            body = l.lstrip()[2:].strip()
            for m in HISTORY.finditer(body):
                if not NOT_AN_ID.match(m.group(0)):
                    errors.append(f"rule 3: line {i + 1}: `{m.group(0)}`")
            if ";" in body and "`" not in body:
                warnings.append(f"rule 2: line {i + 1}: a semicolon")
            depth = deep = 0
            for ch in body:
                depth += ch == "("
                depth -= ch == ")"
                deep = max(deep, depth)
            if deep > 1 and i >= start:
                warnings.append(f"rule 2: line {i + 1}: nested parentheses")
            para.append((i, body))
        else:
            if para and para[0][0] >= start:
                last = para[-1][1]
                first = para[0][1]
                if last and last[-1] not in ".:" and not last.startswith("-"):
                    warnings.append(f"rule 2: line {para[-1][0] + 1}: the comment does not end a sentence")
                if first and first[0].islower() and not first.startswith("-"):
                    warnings.append(f"rule 2: line {para[0][0] + 1}: the comment does not begin with a capital")
            para = []
    return errors, warnings


def main():
    args = sys.argv[1:]
    ref = "HEAD"
    if "--base" in args:
        k = args.index("--base")
        ref = args[k + 1]
        del args[k:k + 2]
    everything = "--all" in args
    quiet = "--quiet" in args
    files = [a for a in args if not a.startswith("--")]
    if not files:
        files = sorted(glob.glob("contracts/*.sil"))
        if everything:
            files += sorted(glob.glob(POSITIONS_DIR + "*.sil")) + sorted(glob.glob(COMMITTEE_DIR + "*.sil"))
    bad = 0
    for f in files:
        errors, warnings = check(f, ref)
        if errors:
            bad += 1
        if errors or (warnings and not quiet):
            print(f"{f}: {len(errors)} error(s), {len(warnings)} warning(s)")
            for e in errors[:12]:
                print("  ERROR", e)
            if len(errors) > 12:
                print(f"  ... {len(errors) - 12} more")
            if not quiet:
                for w in warnings[:8]:
                    print("  warn ", w)
    print(f"{len(files)} file(s), {bad} with errors")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
