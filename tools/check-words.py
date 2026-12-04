"""Lists the words docs/PRINCIPLES.md says not to write, in the living documents, the scripts and the tool's texts.

    python tools/check-words.py [FILE ...]

With no file: the living set below (the scripts of contracts/ and contracts/committee/, not contracts/legacy; their
pages; the principles and the goal; the glossary, the runbook and the tool's texts). A line is passed over where it
quotes the word to forbid or retire it (a review's record, a line that carries `was:` or `not:`). In
docs/PRINCIPLES.md its own table of retired words is passed over, and so is a word it quotes or denies ("no
dealer", 「業者」). "clearing house" is not a word retired: it is the goal's own sentence. Exit code 1 where a word
is found.
"""
import glob, io, os, re, sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
LIVING = [
    "docs/GLOSSARY.md", "docs/RUNBOOK.md", "docs/GOAL.md", "docs/PRINCIPLES.md",
    "crates/kpf-cli/src/lib.rs", "crates/kpf-cli/src/entrance.rs", "crates/kpf-cli/src/bilateral_cmds.rs",
    "crates/kpf-cli/src/reserve_cmds.rs",
]
LIVING_GLOBS = ["contracts/*.sil", "contracts/*.md", "contracts/committee/*.sil", "docs/spec/**/*.md"]
WORDS = [
    r"(?<!創)業者", r"リザーブ相手", r"引き受け", r"\bdealer", r"\bthe house\b", r"clearing part(y|ies)", r"cross trader",
    r"market maker", r"against a reserve", r"never paid", r"always pays", r"takes on the other side",
    r"carries the other side", r"paid for carrying",
    # The reserve's old name (not a document's file name, which records cite as it is), and the side behind it as
    # a role.
    r"(?-i:shard|Shard)", r"clearing side", r"clearing counterpart",
    # A reserve as a counterparty by kind.
    r"reserves? (is|are|as) (the|a) counterpart", r"counterparty (of|to) (all|every)",
    r"takes the other side of (all|every)",
    # The side in the position and the side behind its reserve written as two kinds of party, in one line.
    r"\b(the|its) user\b.*\b(reserve's holder|reserve holder|holder of the reserve)\b",
    r"\b(reserve's holder|reserve holder|holder of the reserve)\b.*\b(the|its) user\b",
]
# Sections that are records of retired words, old beside new: passed over whole.
RECORDS = {
    "docs/PRINCIPLES.md": ("## Words not to write",),
    "docs/GLOSSARY.md": ("## Chosen while renaming", "## Old words, new words"),
}
PASS = re.compile(r"\bwas:|\bnot:|check-words|PRINCIPLES", re.I)
pat = re.compile("|".join(WORDS), re.I)
# docs/PRINCIPLES.md: a word in quotes or denied ("no dealer", "no clearing party") is named, not used.
NAMED = re.compile(r"「[^」]*」|\"[^\"]*\"|\bno\s+(clearing\s+)?\w+", re.I)


def living():
    out = list(LIVING)
    for g in LIVING_GLOBS:
        out += sorted(p.replace(os.sep, "/") for p in glob.glob(os.path.join(ROOT, g), recursive=True))
    return [os.path.relpath(p, ROOT).replace(os.sep, "/") if os.path.isabs(p) else p for p in out]


files = sys.argv[1:] or living()
hits = 0
for rel in files:
    path = rel if os.path.isabs(rel) else os.path.join(ROOT, rel)
    if not os.path.exists(path):
        continue
    key = os.path.relpath(path, ROOT).replace(os.sep, "/")
    principles = key == "docs/PRINCIPLES.md"
    records = RECORDS.get(key, ())
    table = False
    for n, line in enumerate(io.open(path, encoding="utf-8", errors="replace"), 1):
        if records and line.startswith("## "):
            table = line.startswith(records)
        if table or PASS.search(line):
            continue
        if pat.search(NAMED.sub(" ", line) if principles else line):
            hits += 1
            print(f"{rel}:{n}: {line.strip()[:150]}")
print(f"{hits} line(s) with a word docs/PRINCIPLES.md retires, in {len(files)} file(s)")
sys.exit(1 if hits else 0)
