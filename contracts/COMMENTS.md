# Comments in `.sil`

The rules are KOB's (`vendor/kob/docs/development.md`, "Code style", rules 1 to 4 and 11 to 13).
They apply to new and changed scripts. A change that only applies them is a commit of its own.

1. **80 columns.** Wrap comments by hand. Code lines are not wrapped for this.
2. **Plain sentences.** Start with a capital, end with a period, one idea each. No chains of
   clauses built from colons, semicolons or nested parentheses. Three or more things are a
   bullet list.
3. **The code as it is.** No dates, no review or run ids, no people, no history ("was",
   "no longer", "since"). They belong in the commit and in `docs/`.
4. **Why, not what.** Delete a comment that restates the next line. A rationale of more than
   about 6 lines moves to `docs/spec/` and the comment links to it.
5. **The header** is at most about 30 lines, between the pragma and the contract. In order:
   - one or two sentences that say what the script is;
   - `// Entries:` and a line or two for each entry, its name first;
   - `// State:` or `// Reads:` where the script opens an object, with a link to
     `docs/spec/forms.md` for the layouts;
   - links to the design (`docs/ARCHITECTURE.md` and a section number).
6. **A paragraph, a comment.** Inside an entry, the code is in paragraphs separated by one
   blank line. Each paragraph that holds an invariant has a short comment above it that names
   the invariant: a label of one to three words and a period, then one or two sentences.
   Example: `// Stray guard. No other object of this id is spent.`
   Say only what the `require`s below it enforce. `KpfBackedCloseEmpty.sil` is the example to follow.
7. **Comment-only edits.** Change full-line comments and blank lines only. Never touch a code
   line, its indentation or its trailing comment. The artifacts must not change.

Check a change: `python tools/check-sil-comments.py` (every script; or name the files).
It holds a script to rules 1, 3, 5 and 7 and warns on rule 2.

The position family's 26 scripts (`thin_artifacts::POSITIONS`) are in `legacy/positions/` and
are not rewritten. The committee's 4 (`committee_artifacts::COMMITTEE`) are in `committee/`; they
were written before these rules and are not rewritten yet. `python tools/check-sil-comments.py
--all` checks them too.

Open: fifteen scripts have headers longer than rule 5 allows (`KpfBiState`, `KpfBiStateBehind`,
`KpfBiAnswerWithdraw`, `KpfBiAnswerWithdrawBehind`, `KpfBiAnswerCloseBehind`, `KpfBiApplyWithdrawBehind`,
`KpfResSettleBilateral`, `KpfOfferPlaceBilateral`, `KpfOrderPlace`, `KpfOrderMatch`, `KpfOrderMatchBehind`,
`KpfResCallPayBilateral`, `KpfResTakeLeg`; the two answers since build STEP; `KpfBiStateLegsBehind` and
`KpfBiAnswerCloseLegsBehind` since build STEP-LEGS). A comment-only commit moves their rationale to
`docs/spec/forms.md`. Until then, new header lines in them state the code as it is and link
the design (the statement layout and the steps: `docs/DESIGN-LAYOUT-W3.md`).
