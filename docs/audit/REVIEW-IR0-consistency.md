# Review IR0: documents against code (consistency pass)

Scope: the repository at `b47a42d` (branch `review/2026-12-07`), read only. Four checks of the living documents and
the tool's texts against the scripts, the pinned artifacts and the command line. Nothing was compiled or run:
`cargo` was left alone, no chain node was asked, and Python does not start on this machine, so check 3 was reproduced
with Node.js from `tools/check-words.py`'s own lists (the port was tried on planted lines first). Compiled sizes are
read from the pinned manifests (`contracts/artifacts/manifest.json`, `bilateral/`, `either/`, `committee/`); stack
depths and storage masses are printed by tests, were not measured again, and are not judged here.

A quote is exact, with its file and line (a line break inside a quote is dropped; in 3.1 to 3.3 a retired word is replaced by a bracketed note, so that this page does not use it). "Superseded in the page" means the page itself corrects the figure further
down, so the first figure reads as a current size to a reader who stops there.

## Check 1: script sizes and counts

| # | Where | The document says | The code says | Suggested fix |
|---|---|---|---|---|
| 1.1 | `docs/spec/scripts/KpfBiAnswerClose.md:33-34` | "**Sizes.** 2,412 bytes compiled (estimate 2,700)." and "the most a run asked of the stack was 118 of 244" | `contracts/artifacts/bilateral/manifest.json`: `KpfBiAnswerClose` `script_len` 3298. The same page, :50-51: "3,298 bytes compiled (2,412 before; ...)" and "122 of 244" (superseded in the page) | Put the current figures in the first "Sizes" paragraph, or head it "at step 2" |
| 1.2 | `docs/spec/scripts/KpfBiAnswerWithdraw.md:32-33` | "1,979 bytes compiled (estimate 2,150)" and "112 of 244" | manifest: `KpfBiAnswerWithdraw` 2189. Page :45: "2,189 bytes compiled (1,979 before)" and "116 of 244" (superseded in the page) | As 1.1 |
| 1.3 | `docs/spec/scripts/KpfBiHandOver.md:41-42` | "678 bytes compiled (665 before review T29; estimate 750)" | manifest: `KpfBiHandOver` 701. Page :49: "701 bytes compiled (678 before)" (superseded in the page) | As 1.1 |
| 1.4 | `docs/spec/scripts/KpfBiState.md:56` (and :24 "1,952 to 1,960 bytes") | "1,952 bytes compiled (1,568 before review T29, 1,842 before its second round; ...)" | manifest: `KpfBiState` 1919. Page :65: "1,919 bytes compiled (1,960 before)" (superseded in the page) | As 1.1 |
| 1.5 | `docs/spec/scripts/KpfOrderMatch.md:50` | "**Sizes.** 2,996 bytes compiled" | manifest: `KpfOrderMatch` 3061. Page :77: "3,061 bytes compiled (2,996 before)" (superseded in the page) | As 1.1 |
| 1.6 | `docs/spec/scripts/KpfOrderMatch.md:46` | "**The stack.** The entry has 24 arguments." | `contracts/artifacts/bilateral/KpfOrderMatch.json`: entry `match` has 25 params (also `bilateral_legs.rs`, `two3_library`: `("KpfOrderMatch", "match", 25)`). Page :76: "With 25 arguments" | Say 25 at :46, or head :46 as the first writing |
| 1.7 | `contracts/README.md:133` | "### A switch a side (28)" | The table under it has 29 rows; `contracts/artifacts/either/manifest.json` has 29 contracts; `either_artifacts.rs:27` `EITHER: [&str; 29]`; the same README, :46, says "the 29 of a switch a side" | Heading to (29) |
| 1.8 | `contracts/README.md:52` | "the 31 of a switch a side in `artifacts/either/`" | 29 scripts there (30 JSON files with the manifest, 31 files with `SHA256SUMS`) | "the 29" |
| 1.9 | `crates/kpf-protocol/src/either_artifacts.rs:4-13` (module comment) | "Script sizes (compiled bytes, version 1), as pinned: ..." and "`either_engine.rs` holds them to these numbers." | 14 of its 28 figures are not the pinned ones: `KpfOrderPlaceBehind` 919 (916), `KpfResTakeLeg` 2,427 (2,425), `KpfOrderMatchBehind` 3,155 (3,178), `KpfBiStateBehind` 1,688 (1,964), `KpfResApplyLeftBilateral` 2,660 (2,692), `KpfResWithdrawBilateral` 1,855 (2,326), `KpfBiStateLegsBehind` 1,701 (1,979), `KpfResApplyLeftManyBilateral` 3,599 (4,926), `KpfBiMergeBehind` 2,902 (2,970), `KpfResTakeLegFee` 2,575 (2,573), `KpfOrderMatchBehindFee` 3,298 (3,317), `KpfResApplyLeftFeeBilateral` 5,095 (6,416), `KpfBiMergeHoldingFeeBehind` 3,061 (3,111), `KpfBiNetHoldingFeeBehind` 4,545 (4,547). `either_engine.rs` `sizes_and_masses` pins the manifest's figures | Replace the list with a pointer to `contracts/artifacts/either/manifest.json` |
| 1.10 | `docs/GLOSSARY.md:14-15` | "`library create --form bilateral` the 93 (the fourteen and four twins of a holding fee) and a bilateral registry" | `bilateral_build.rs:51-53` `bilateral_lib_names()` = the 75 + `BILATERAL` (19) + `EITHER` (29) = 123; `library_genesis_masses` asserts 123 | "the 123 (the 75 of the default library, the 19 of both margins in the position, the 29 of a switch a side)" |
| 1.11 | `crates/kpf-cli/src/lib.rs:232-233` (help of `registry sync`) | "A library of the 94 (or 93, 92 or 89) and its registry of bilateral anchors" | The tool writes 123 (item 1.10); `bsync.rs` reads `bilateral_lib_names()` | "of the 123" (older libraries are read as the smaller sets the code still accepts) |
| 1.12 | `crates/kpf-cli/src/bilateral_cmds.rs:59-61` (help of `library create --form bilateral`); also `bilateral_build.rs:52, 56, 182` | "the default library's 75 scripts, the fourteen, five twins of a holding fee and the nineteen of a reserve on either side (123, ...)" | 75 + 14 + 5 + 19 = 113. `BILATERAL` is 19 (the fourteen and the five); `EITHER` is 29. The command's own output, :626, says "the twenty-nine of a reserve on either side" | "the 75, the nineteen of both margins in the position (the fourteen and five twins of a holding fee) and the twenty-nine of a switch a side"; "nineteen" to "twenty-nine" in the three comments |
| 1.13 | `docs/spec/scripts/KpfStmtDisputePoint.md:19`; `docs/spec/scripts/KpfOrderMatch.md:42` | ":19 (KpfTOpen, KpfTAdd, KpfTBoth, KpfStmtState and what applies, disputes or ends a statement)" serve a position; :42 "as the frozen `KpfTMatch`'s" | `KpfTOpen`, `KpfTAdd`, `KpfTBoth`, `KpfTMatch` exist only as `contracts/legacy/positions/*.sil` (built into a library only with cargo's `legacy` feature: `contracts/README.md:66-69`) | Name the scripts of the live forms, or say "the thin family's, in `contracts/legacy/positions/`" |
| 1.14 | `docs/spec/scripts/README.md:5-6` | "A script links to its page with `// Rationale: docs/spec/scripts/<Name>.md.`" | 15 pages have a script with no such line: 12 of the switch a side (the README itself says at :11-12 "each script's header names the paper, not its page") and 3 older ones: `KpfBiHandOver`, `KpfBidMatch`, `KpfOrderMatch`. No `Rationale:` link in a script points to a missing page (57 scripts, 0 broken) | Add the line to the three, and say at :5-6 that the switch a side's pages are linked from this README alone |
| 1.15 | `contracts/README.md:66-77` (the legacy list) | Names `legacy/positions/`, the three earlier families, and "`legacy/KpfResStateShortBilateral.sil` and `legacy/KpfResCallCloseBehind.sil`" | `contracts/legacy/` also holds `KpfResStateBilateral.sil`, `KpfResVoidWithdrawBilateral.sil`, `Trivial.sil` and `stubs/` (3 files), named by no document searched | One line naming them (low) |

Each of the 126 scripts of `contracts/` appears once in the Map of `contracts/README.md` with the manifest's size (the
four of `contracts/committee/` are described under "The committee" there). The README of `docs/spec/scripts/` does not
say that each script has a page (it says what a page holds and that a family shares one), so the 83 non-legacy
scripts with no page of their own are not a mismatch.

## Check 2: "built" and "not built" claims

### 2a. `docs/PRINCIPLES.md`, "Where the code is not yet so"

| # | Where | The document says | The code says | Suggested fix |
|---|---|---|---|---|
| 2.1 | `docs/PRINCIPLES.md:61-63` | "The 171 family stays until the 249 form has what it has (options, token legs, bids, offers, marks, parts, the holding fee, calls)" | The same page, :70-77 and :77-88, says the 249 form has the holding fee (six twins: `FEE_TWINS_BEHIND`, `either_artifacts.rs:40`) and the call (`KpfResCallPayBilateral`, `CALL_BEHIND`; `either_cmds.rs` HELP "A reserve of this form is called by the note it cannot pay"). A side is offered and taken (`KpfOfferTakeBehind`) | Take "the holding fee, calls" out of the list; say of offers "of a whole position" |
| 2.2 | `contracts/README.md:30-31` | "It has what the form with a switch a side has not yet (options, token legs, bids, offers, marks, parts, calls, its holding fee)" | As 2.1 | As 2.1 |
| 2.3 | `docs/PRINCIPLES.md:64-65` | "The 249 form is the shape's entry and end, uncalled, with part payments to a key" | The same paragraph, :77-88, describes the call, the claims and the share; `either_cmds.rs:1-3` (module comment) repeats "the shape's entry and end, uncalled" above a HELP that documents the call | Drop "uncalled" here and in `either_cmds.rs:2` |
| 2.4 | `docs/PRINCIPLES.md:66-67` | "A reserve of this form takes no statement: nothing calls it" | :77: "A reserve that cannot pay in full is called by the note it cannot pay"; `either.rs:46` `CALLED`; `either_cmds.rs:770` prints "CALLED: a note asked more than it held free of its claims" | "nothing states a call for it" |
| 2.5 | `docs/PRINCIPLES.md:83-84` | "Not built on it: a withdrawal from the position; at the command line, a refund, a void, a lapse and the answers of a row or a price." | `either_cmds.rs:98`: "Not built, refused: a withdrawal from the position, a key apart, a refund of such an order"; :134 refuses `statement lapse`, `void`, `dismiss` and `kill`; :345 refuses a key apart | Add "a key apart" and "a dismiss, a kill" (low) |

### 2b. Other pages that say the form is not built, or gated

| # | Where | The document says | The code says | Suggested fix |
|---|---|---|---|---|
| 2.6 | `docs/spec/forms.md:76, 143, 178, 203`; `docs/spec/scripts/KpfBiAnswerClose.md:4`, `KpfBiAnswerPrice.md:4`, `KpfBiAnswerWithdraw.md:4`, `KpfBiHandOver.md:4`, `KpfBiMerge.md:4-5`, `KpfBiNet.md:4`, `KpfBiState.md:5-6`, `KpfOrderMatch.md:4-5` (12 places) | "Of the build with the feature `bilateral` alone" (and, in the last five, ": in no library of the default build") | There is no such gate: `kpf-protocol/Cargo.toml` has only `legacy`; `kpf-artifacts/Cargo.toml`: "This feature gates nothing"; `docs/GLOSSARY.md:91`: "Was the cargo feature of the bilateral form. Since `DESIGN-SWITCHES.md` Part A every build serves both forms". `bilateral_lib_names()` writes these scripts into the library `library create --form bilateral` makes | "Of the library made with `library create --form bilateral`" |

### 2c. `docs/DESIGN-OPEN.md` (2 December 2026): rows that are stale at `b47a42d`

| # | Where | The document says | The code and papers say | Suggested fix |
|---|---|---|---|---|
| 2.7 | `docs/DESIGN-OPEN.md:23-24` | "nothing more is built of scripts, and nothing more is run on the testnet." | Built since: step 1's hardening (3 Dec, `docs/DESIGN-STEP1-HARDENING.md:5-7`: `KpfStmtState`, `KpfStmtDisputePoint`, `KpfResOpen` changed), the offered side (`KpfOfferPlaceBilateral`, `KpfOfferTakeBilateral`, 3 Dec), five twins of a holding fee, and 29 scripts of the switch a side (4-5 Dec); live runs 35 and 36 (`docs/LIVE-35.md`, `LIVE-36.md`, 3 Dec) | Mark the sentence as the state of 2 December, or put the page in `docs/legacy/` |
| 2.8 | `docs/DESIGN-OPEN.md:24` | "What is built stays as it is (the default library of 75; behind the feature `bilateral`, steps 1 and 2 of the bilateral position, with their open findings)." | The default library is still 75 operations (`thin_artifacts.rs:149`), but the bilateral library is 123 names with no feature gate (2.6) | As 2.7 |
| 2.9 | `docs/DESIGN-OPEN.md:20` | "a library's genesis at a block's storage mass (85 scripts at 7 KAS a copy: 98 %)" | Now 123 names, 126 outputs, 12 KAS a copy, storage mass 419,961 of 500,000 (`docs/DESIGN-RESERVE-EITHER-SIDE.md:3632-3633`, `library_genesis_masses`) | Date the measurement (it is a record of 2 December) |
| 2.10 | Row **A**, `docs/DESIGN-OPEN.md:31` | "any key states; the bond is of the position's pot whatever is asked; no least dispute period (X13)" ... "**critical as built** (any reserve of a registry emptied by anyone at no risk: shown at the engine)" | Built 3 Dec (`DESIGN-STEP1-HARDENING.md:85-100`): a dispute period under 600 is refused (`DISPUTE_MIN = 600`, `KpfStmtState.sil:119`, `KpfOrderMatch.sil:52,211`), a stranger's withdrawal and liquidation are refused when stated, a lapse's half is burned. Not closed (:102-108): step 4 (a leg nobody entered, a mark below nothing, a false call's outputs, the owner's own false statement) | Rewrite the state column: step 1 built, step 4 open |
| 2.11 | Row **B**, :32 | "in A's paper (its part 4); then with D" | A delegate watch is built (`executor run --watch-for`, `docs/GLOSSARY.md:133-141`); `docs/ACCEPTANCE-BREAK-EVEN.md` (3 Dec) measures what a lie gains against a watch; a reserve that watches for a position is not built | State what is built (the Executor's watch) and what is not |
| 2.12 | Row **C**, :33 | "no paper yet: what each form does under a lie and under silence" | Four papers exist: `DESIGN-COMMITTEE-LIMITS.md` ("Matter C of `DESIGN-OPEN.md`"), `DESIGN-COMMITTEE-STAKE.md`, `DESIGN-JUDGE-FROM-SEATS.md`, `DESIGN-STAKE-BUNDLE.md`; the Status lines of the first three say nothing is built from them | "paper written; not built" |
| 2.13 | Row **D**, :34 | "steps 1 and 2 built and run; a paper for the rest to be written" | `DESIGN-BILATERAL-REST.md` is that paper (its Status: "matter D"); step 3 (the offered side) is built and run (`DESIGN-STEP3-OFFERED.md`, `LIVE-36.md`); a least dispute period for a template is built (`KpfOrderMatch.sil:52,211`; `docs/spec/scripts/KpfOrderMatch.md`, "The least dispute period"); the holding fee, merge and net are built in both older forms | Update the state column |
| 2.14 | Row **E**, :35 | "research read by a reviewer; a paper after D" | `DESIGN-SHARD-SERVICES.md` is the paper (its Status: "matters E, F and G of `DESIGN-OPEN.md`"). A reserve behind either side, and legs with several counterparties, are built as the 249 form | "paper written (DESIGN-SHARD-SERVICES.md)" |
| 2.15 | Row **F**, :36 | "research read by a reviewer: not yet a form; after A" | Same paper as 2.14 covers F; still not built; "after A" is met in part (2.10) | As 2.14 |
| 2.16 | Row **G**, :37 | "to be said again once D, E, F are on paper" | D, E, F are on paper (2.13-2.15); `DESIGN-WHOLE.md` synthesises them; `docs/PRINCIPLES.md` of 3 Dec states the two switches and the skeleton first (its lines 3 and 7) | Replace with the pointer to PRINCIPLES.md and DESIGN-WHOLE.md |
| 2.17 | Row **H**, :38 | "a match of 4.4 kB and statements of 3.5 kB against the measure of 1 kB; a library's genesis at a block's limit" | `KpfOrderMatch` is 3,061 bytes, `KpfOrderMatchBehind` 3,178; a match of two sides behind with both orders resting is 13,366 bytes (`KpfOrderMatchBehind.md:28`); the genesis is settled at 12 KAS a copy (2.9) | Date or refresh the figures; "optimise at the end" still stands |
| 2.18 | "The order" and "Where it stands", :43-48, :56 | "1. **A with B's first part** (the paper under way)" ... "Nothing of scripts was built from them and nothing run on a node." | Items 1 to 5 are on paper (2.10-2.16); scripts were built and run after the page (2.7) | Mark the list as the order of 2 December and say where the work went |
| 2.19 | Row **I**, :39 | "no runbook; reviews T23 and later have no file under `docs/audit/`" | `docs/RUNBOOK.md` and `docs/THREAT_MODEL-WHOLE.md` exist (the row's state column says so). Still true: `docs/audit/` ends at `REVIEW-T22-tools.md`; T23 to T42 are sections of the DESIGN papers | None needed; the row text is the matter, its state column is current |

Related, outside DESIGN-OPEN: `docs/RUNBOOK.md:6-8` ("Anyone can empty any reserve of a registry at no risk ... a position opened with a
seed of its own and a dispute period of nothing states a ledger note that the reserve pays, and it is applied at once")
and `docs/THREAT_MODEL-WHOLE.md:12-15` say the same "as built"; the path described is refused since step 1 (2.10:
"refused when stated at 0, 1, 599; at 600 taken", `DESIGN-STEP1-HARDENING.md:90`). Fix: the same as 2.10.

## Check 3: the words of `docs/PRINCIPLES.md`

`tools/check-words.py` lists 188 files (the glossary, the runbook, the goal, the principles, four tool-text sources,
`contracts/*.sil`, `contracts/*.md`, `contracts/committee/*.sil`, `docs/spec/**/*.md`). Its rules were reproduced exactly
(lists, pass-over of lines that carry `was:`, `not:`, `check-words` or `PRINCIPLES`, the two record sections, the
quotes and denials in the principles) and tried on planted lines.

Result on its own set: **0 hits**. One line is passed over by design: `docs/GOAL.md:81` (carries `not:`). With the
pass-over switched off, nothing else in the 188 files matches.

Outside its set, the same rules find:

| # | Where | The document says | Rule that matches | Suggested fix |
|---|---|---|---|---|
| 3.1 | `README.md:9` (the repository's first page) | "A [the retired two-word term for a party that clears]'s reserve stands behind many positions; a user is paid as far as it holds." | the table's row for a party that clears for others (the `WORDS` rule on that two-word term); "a user is paid as far as it holds" also reads as one kind of party paid by another | "A reserve, one side's own, stands behind that side's positions; each is paid as far as it holds" |
| 3.2 | `docs/MARKETS.md:32` | "...the two who trade with each other need no hedge; a [same term] that hedges prices it in its spread." | the same row | "a participant that hedges" |
| 3.3 | `crates/kpf-cli/src/ocmds.rs:157` (the pair-explanation text of the oracle family, under `kpf legacy`) | "...Its bond is [never] [paid] to you in this version: a refuted claim costs its proposer the claim's bond ..." | the table's row on a user who is not paid (two words, adjacent in the text) | The sentence belongs to a frozen family; if the text stays, add `was:` or `not:` to the line, or say "not built" |
| 3.4 | `docs/DESIGN-RESERVE-EITHER-SIDE.md:2741, 2916` (not in the living set) | a claim "never" (then) "paid" about a share below a note's least | false positives: the sense is a claim of a called reserve, not a user | none |

Gaps in the checker (not hits): (a) its file list omits `crates/kpf-cli/src/either_cmds.rs` and `bwatch_either.rs`
(tool texts of the 249 form; no hit in either today), `README.md` and `docs/MARKETS.md` (3.1, 3.2), and
`docs/README.md`; (b) the table's last row (two words, one Japanese, one English) has no
rule in `WORDS`; a line search of the living set finds no use of either; (c) the pass-over `PRINCIPLES` is
case-insensitive, so any line that says "principles" is skipped whole. Suggested fix: add the files in (a) to
`LIVING`, and the two words in (b) to `WORDS`.

## Check 4: `docs/GLOSSARY.md` against the code

| # | Where | The document says | The code says | Suggested fix |
|---|---|---|---|---|
| 4.1 | `docs/GLOSSARY.md:11-14` | "the two forms are still two families of scripts (a bilateral position of 183 bytes, a reserve-backed position of 171) in two libraries" | Three forms stand: 183, 171 and 249 (`EITHER_MOVING_LEN`, `either.rs:33`; `docs/PRINCIPLES.md:59-63`; `docs/spec/forms.md:5-9`) | Add the 249 form as the third and give it a row in "The words" |
| 4.2 | `docs/GLOSSARY.md:14-15` | "the 93 (the fourteen and four twins of a holding fee)" | 123 names (item 1.10) | As 1.10 |
| 4.3 | `docs/GLOSSARY.md:18` | "such a position is merged by both keys alone, and not netted yet" | `KpfBiMergeHoldingFee` (2,599 bytes) and `KpfBiNetHoldingFee` (6,902) exist and are pinned; `docs/PRINCIPLES.md:92-93`: "merged and netted in both" | "merged and netted" |
| 4.4 | `docs/GLOSSARY.md:19-20` | "A position with both sides cross is not designed." | Built as the "both" cell of the 249 form (`KpfOrderMatchBehind` "a side, or both, is behind a reserve"; `KpfBiCloseBothBehind`; `docs/PRINCIPLES.md:66-68`) | Delete the sentence, or say "both sides behind: the 249 form" |
| 4.5 | `docs/GLOSSARY.md:83` (the fee row) | "a fee the reserve's holder pays is not built (B.5)" | `crates/kpf-cli/src/lib.rs:48-51`: "The four cells are built: ... a reserve and a fee (B.5)"; `docs/DESIGN-SWITCHES.md:6-8`: B.5 built; `docs/PRINCIPLES.md:92` | "built in both older forms and on the 249 form" |
| 4.6 | `docs/GLOSSARY.md:209` (old words table) | "in the box / behind" becomes "isolated / cross" | "behind" is now a current word of the principles ("a side behind a reserve") and of 20 script names (`Kpf*Behind*`) | Say "behind" is the current word for a side backed by its own reserve, in the 249 form |
| 4.7 | `docs/GLOSSARY.md:227` | "stated change, change, claim, declaration, proposal" become "statement" | `claim` is a current word of the 249 form: a note a called reserve cannot pay (`KpfResCallPayBilateral`; `either_cmds.rs` HELP "its claims"; `docs/NAMING-AUDIT.md` keeps "claim") | Add `claim`, `share`, and `back` (`reserve back`) to "The words"; take `claim` out of the old list or give its sense |
| 4.8 | `docs/GLOSSARY.md:70` | "**call**, **call close** ... A reserve below its lower level; each position under it closed at the call's prices" | True of the 171 family (`KpfResCallClose`). On the 249 form `reserve call`, `call-close` and `call-end` are refused (`either_cmds.rs:136`); a reserve is called by a note it cannot pay and its positions are closed one by one, no price said for a whole reserve | Add the second sense |
| 4.9 | `docs/GLOSSARY.md:65` | "**merge**, **net**, **novate**, **split**" | `novate` is only `KpfTNovate` in `contracts/legacy/positions/` (and `kpf legacy pos-novate`); no live script or command | Drop `novate` from the live words or mark it legacy |
| 4.10 | `docs/GLOSSARY.md:113` | "`position hand-over --price` (was `--paid`)" | `either_cmds.rs:74-77` documents `position hand-over ... [--paid KAS]` again, for what a leaver behind is paid into its reserve; `bilateral_cmds.rs:147` has `--price` | Say both flags, and their senses |
| 4.11 | Commands in `COMMANDS` (`lib.rs:336-359`) not in the glossary | The glossary names 105 of 106 dispatched commands (whole, or in its old-to-new lists; the two probes by `probe-*`) | Missing: `reserve back`. `offer refund` appears only as the word `refund` of orders (:263) | Add both to "Verbs coined" |
| 4.12 | Flags of the 249 form (`either_cmds.rs` HELP) | The glossary's flag lists (:128-167) stop at step 3 and live run 36 | Not named in the glossary: `--takes-behind`, `--market-only`, `--coins-only`, `--positions`, `--prices`, `--forgo`, `--take` | One bullet, "Flags of the switch a side" |
| 4.13 | Script names in the code, not in the glossary | The glossary names 7 non-legacy scripts (`KpfStmtState`, `KpfResCallClose`, `KpfObject`, `KpfPriceNote`, `KpfExit`, `KpfBiHandOver`, `KpfResApplyLeftOption`) | 123 of the 130 non-legacy scripts are unnamed there, among them all 29 of the 249 form: `KpfResOpenBilateral`, `KpfOrderPlaceBehind`, `KpfOrderCancelBehind`, `KpfResTakeLeg`, `KpfOrderMatchBehind`, `KpfBiStateBehind`, `KpfBiAnswerCloseBehind`, `KpfBiAnswerPriceBehind`, `KpfResApplyLeftBilateral`, `KpfResWithdrawBilateral`, `KpfBiDepositBehind`, `KpfBiCloseBothBehind`, `KpfBiStateLegsBehind`, `KpfBiAnswerCloseLegsBehind`, `KpfBiAnswerPriceLegsBehind`, `KpfBiCloseBothLegsBehind`, `KpfResApplyLeftManyBilateral`, `KpfBiMergeBehind`, `KpfBiNetBehind`, `KpfResTakeLegFee`, `KpfOrderMatchBehindFee`, `KpfBiAnswerPriceHoldingFeeBehind`, `KpfResApplyLeftFeeBilateral`, `KpfBiMergeHoldingFeeBehind`, `KpfBiNetHoldingFeeBehind`, `KpfResTakeHandOver`, `KpfBiHandOverBehind`, `KpfOfferTakeBehind`, `KpfResCallPayBilateral`. The suffixes `Behind`, `LegsBehind`, `Bilateral` (of `KpfRes*`) and `HoldingFee`/`Fee` have no row beside `Called`, `Many`, `OneLeg` (:250-251) | Add the suffixes to "Old words, new words" or point to the Map of `contracts/README.md` |

Glossary entries that name a script now in `contracts/legacy/`: none. `KpfResStateShortBilateral` and
`KpfResCallCloseBehind` (moved there at `b47a42d`) are not named in the glossary; `KpfExit` (moved out of legacy on
30 November with the other three committee scripts) is in `contracts/committee/`, and the glossary's `KpfExit` row is
right.

Checked and consistent:

- Sizes of the 249 form: all 29 figures of the `sizes` array in `either_engine.rs` (`sizes_and_masses`) equal the
  `script_len` of `contracts/artifacts/either/manifest.json`; the 29 sizes in the "Sizes and stack" lines of the twelve
  pages of that form (`KpfBiAnswerCloseBehind`, `KpfBiCloseBothBehind`, `KpfBiHandOverBehind`, `KpfBiMergeBehind`,
  `KpfBiStateBehind`, `KpfOrderMatchBehind`, `KpfOrderPlaceBehind`, `KpfResApplyLeftBilateral`,
  `KpfResCallPayBilateral`, `KpfResOpenBilateral`, `KpfResTakeLeg`, `KpfResWithdrawBilateral`) equal the manifest.
- `built_scripts_unchanged` (`either_engine.rs`): the SHA-256 of `contracts/artifacts/manifest.json`
  (31565097064f283d...) and of `contracts/artifacts/bilateral/manifest.json` (421e0861c840fe9a...), line endings made
  LF, equal `DEFAULT_MANIFEST` and `BILATERAL_MANIFEST`; none of the 29 is in `SCRIPTS` or `BILATERAL`. The
  either manifest has no digest pin (its digest is 5be45c7a1ff38d81...).
- The last "as built" section of `docs/DESIGN-RESERVE-EITHER-SIDE.md` (:3565-3690): the nine sizes of its table
  (1,964, 1,979, 2,871, 2,961, 2,692, 4,926, 6,416, 1,843, 2,326) equal the manifest; "123 names" = 75 + 19 + 29
  (`SCRIPTS`, `BILATERAL`, `EITHER`); "126 outputs at one copy" = 123 and a second `KpfPriceCite`, `KpfResTakeLeg` and
  `KpfResTakeLegFee` (`bilateral_lib_copy_least`); "11.29 KAS, so 12 KAS a copy" is `bilateral_lib_copy_least(1)`
  worked by hand (127 x 4e12 / 450,000, rounded up to a KAS); the retired scripts are in `contracts/legacy/`; every
  name it gives as built exists in the code (`closed_by_anyone`, `brought_back`, `share_paid`, `share_ended`,
  `close_by_anyone`, `back_behind`, `call_duties`, `close_called`, `prices_at`, `reading_at`, `closed_by_anyone_of`,
  `note_apply`, `back`), and every name it gives as retired is gone (`SHORT_DISPUTE`, `short_*`, `call_list`,
  `EitherObj::Call`, `CallPointed`); `Either::netted` refuses two markets (`either.rs:1496`).
  Not re-measured: 11,228 bytes, mass 419,961, anyone's close of 4,115 to 4,290 bytes, the stack depths.
- `contracts/README.md`: all 126 sizes of the Map equal the manifests; its counts 19, 58, 20, 78 (= 58 + 20), 75 and
  3 objects, 123, 126, 4 and 26 (`legacy/positions/`) agree with the files.
- State sizes: 183 (`BILATERAL_MOVING_LEN`), 249 (`EITHER_MOVING_LEN`), 138 (`MOVING_LEN`), 216 (`BILATERAL_SHOWN`), 171,
  420 and 69 of a reserve (`either.rs:1185`) agree with `PRINCIPLES.md`, `forms.md` and the pages.
- Argument counts in the pages (`KpfBiAnswerClose` 20, `KpfBiAnswerPrice` 22, `KpfBiAnswerWithdraw` 19, `KpfBiHandOver`
  10, `KpfBiMerge` 12, `KpfBiNet` 12, `KpfBiState` 12) equal the artifacts' params; "the eight scripts that apply a
  ledger note of legs" (`KpfResApplyLeft.md:79`) and "15 scripts" (`docs/spec/scripts/README.md:31`) equal the lists
  beside them.
- Every script named in the pages, `forms.md`, `PRINCIPLES.md` and the last section above exists in `contracts/` or
  `contracts/committee/`, except the legacy names of 1.13; `KpfStake` (`KpfStmtDisputePoint.md:103`) is in
  `contracts/legacy/` and `contracts/README.md:62-64, 71-73` says it stays there in use. All `// Rationale:` links of
  the scripts resolve to pages; all pages named in `docs/spec/scripts/README.md:10-16` exist.
- `docs/PRINCIPLES.md` claims that hold at `b47a42d`: entry by a match or by `buy`/`sell --reserve` meeting a resting
  order; an addition by a side in the position; an end by close, liquidation or close by both in the three cells;
  withdrawal at once while the reserve owes nothing, with thirty days of fees held; one to six legs, up to four markets
  (a reserve's four rows) with the mark by default and `--market-only`; merged across markets only between marked
  positions; netted within a market; a price a leg; handed over or offered and taken in the four cells (a newcomer
  behind only where the side that stays took a side behind, one leg); a call by the note, claims paid one share, a
  claim owed to a reserve held until paid or written off (`reserve withdraw --forgo`), `reserve back`; the loop's and
  the Indexer's duties on a call (`call_duties`); a disputed price answered by hand alone; the withdrawal from the
  position, the refund, the void, the lapse and the answers of a row or a price refused at the command line; the
  two senses of `--reserve` on `buy`/`sell` (`lib.rs:60` and `either_cmds.rs:43-46`); the holding fee in both older
  forms and the 249 form, with a net of two fees of two ends refused (`KpfBackedNet.sil:234`); an end of thirty days
  on a fee leg of the 171 family and none on the 249 form; "legs are made one only between the same two
  participants" with both margins in the position; "two libraries, two registries, two loops, two chain readers"
  (`bsync.rs`, `follow.rs`, `bwatch.rs`, `bwatch_either.rs`); `position open --a KEY --b HOLDER-KEY` (`lib.rs:84`).
- `docs/GLOSSARY.md`: the 18 objects of :97-98 equal the objects of `COMMANDS`; the `bilateral` row (:91) equals
  `kpf-artifacts/Cargo.toml`; its old-to-new lists cover 105 of 106 dispatched commands (4.11); the seven scripts it
  names exist outside `legacy/`.
- Words: `tools/check-words.py`'s own set gives no hit (check 3); no use of the table's last row's two words in the
  living set.
- `docs/DESIGN-OPEN.md` files named as the places of each row all exist; `docs/audit/` ends at T22 as row I says.
