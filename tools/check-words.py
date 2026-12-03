"""Lists the words docs/PRINCIPLES.md says not to write, in the living documents and the tool's texts.

    python tools/check-words.py [FILE ...]

With no file: the living set below. A line is passed over where it quotes the word to forbid or retire it (the
principles' own table, a review's record, a line that carries `was:` or `not:`). Exit code 1 where a word is found.
"""
import io, os, re, sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
LIVING = [
    "docs/GLOSSARY.md", "docs/RUNBOOK.md", "docs/GOAL.md",
    "crates/kpf-cli/src/lib.rs", "crates/kpf-cli/src/entrance.rs", "crates/kpf-cli/src/bilateral_cmds.rs",
    "crates/kpf-cli/src/reserve_cmds.rs",
]
WORDS = [
    r"業者", r"リザーブ相手", r"引き受け", r"\bdealer", r"\bthe house\b", r"clearing party", r"cross trader",
    r"market maker", r"against a reserve", r"never paid", r"always pays", r"takes on the other side",
    r"carries the other side", r"paid for carrying",
]
PASS = re.compile(r"\bwas:|\bnot:|check-words|PRINCIPLES", re.I)
pat = re.compile("|".join(WORDS), re.I)

files = sys.argv[1:] or LIVING
hits = 0
for rel in files:
    path = rel if os.path.isabs(rel) else os.path.join(ROOT, rel)
    if not os.path.exists(path):
        continue
    for n, line in enumerate(io.open(path, encoding="utf-8", errors="replace"), 1):
        if pat.search(line) and not PASS.search(line):
            hits += 1
            print(f"{rel}:{n}: {line.strip()[:150]}")
print(f"{hits} line(s) with a word docs/PRINCIPLES.md retires, in {len(files)} file(s)")
sys.exit(1 if hits else 0)
