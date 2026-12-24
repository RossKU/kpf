# Sizes on rusty-kaspa v2.3.0: the library compiled for size (17 December 2026)

The library's scripts and the transactions that run them made smaller, after the workspace moved to rusty-kaspa v2.3.0
(`1445c40`). A match behind a written option was 15,157 bytes and a compute mass of 18,997 in the offline walk (15,278
and 20,118 on testnet-10, docs/LIVE-55.md); the founder's measure is about 1 kB reasonable and more than 3 kB huge. The
decisions are 139 to 145 of docs/DESIGN-OPTIONS.md, "As built, the library compiled for size". Nothing was run on a
node: **the library is a new one** (every script's bytes, so every address, changed), and the committee is the same.

## What made it smaller

Three levers were looked at, in the order asked; the third gave almost all of it.

1. **Covenant opcodes, and the indices the engine refuses** (decisions 141 and 142). `OpCovInputIdx` (the input `k`
   of a covenant id) finds an input the script would otherwise be told and hold: the take of a match behind a reserve
   (`KpfOrderMatchBehind`, `KpfOrderMatchBehindOption`: `ta`, `tb` are now places among the library's inputs) and the
   order of a take (`KpfResTakeLeg`, `KpfResTakeOption`: `jo` a place among the reserve's id's inputs). And an index a
   script reads an input by is held by the engine: `KpfObject` and every `slotOf` (84 scripts) hold no range of their
   index (the engine refuses one below zero or past the inputs at the first read). 8 bytes a call of `slotOf`, two
   `require`s of `KpfObject` (in every object input), 21 to 24 bytes a take: about 1,100 bytes over the library, a
   small part of what the compiler gave (`KpfOrderPlace` 803 bytes from the old source and 795 from the new, both
   compiled for size; `KpfResTakeLeg` 2,720 and 2,696). The `who` places, the object's place `k` and `l != self`
   stay (docs/spec/forms.md, "Indices the engine refuses", says why).
2. **What is on chain only for readers** (decision 143). The live forms' typical transactions carry little: no
   payload at a deposit, a match, an apply or an answer; the position's legs at a statement (155 to 182 bytes, which
   the committee's members read to find the market of a disputed price: the statement shows only the legs' root); the
   series at an option's order (240 bytes). The series is also in the placement's `tpl` where the order names a
   reserve (its terms whole, the exposure rule), so 240 bytes there say twice what the chain says once; it is left as
   it is in this branch, since the registry's and the Indexer's readers take the series from the payload
   (`bsync.rs`, decisions 49 to 51 and 115), as they still do on v2.3.0's covenant index (decisions 128 to 138): once
   they read `tpl`, the payload of such an order goes (and an order in the position may show its terms whole, 231
   bytes, in place of their hash and the payload, 273). Nothing else of these transactions is there only
   for readers: an object's state is a hash in its script, the index returns outputs and not states, and the loops
   rebuild the objects these transactions make from their arguments (decision 121), not from a payload.
3. **The compiler** (decision 140; vendor/silverscript/UPSTREAM.md, change 5). The SilverScript fork compiles the
   library with `CompileOptions::optimize_size` (`kpf_artifacts::LIBRARY_OPTIONS`); the committee's scripts and the
   legacy families keep the default and their bytes. Each rewrite leaves the same stacks and fails on the same inputs:
   - an `if`'s two paths meet in the cheaper of the two layouts (a variable assigned in one branch was sunk back under
     every binding above its old slot, at three bytes a binding; now the other path lifts it by one `ROLL`);
   - a reordering by `ROLL` where shorter than through the altstack, and a block's locals dropped in one sweep
     (`TOALTSTACK`, `2DROP`s, `FROMALTSTACK`) where shorter than one by one;
   - a function of one `return` inlined as an expression, its parameters replaced by the arguments (each argument is
     still evaluated once: an argument read twice, or not at all, is bound as before), so no copy of `mv` or `said` is
     made to read eight bytes of it; a function that returns nothing inlined in a block, its locals gone after it;
   - arithmetic of constants done at compile time, where the VM would do it without failing;
   - the last read of a binding moves it (`ROLL`) instead of copying it (`PICK`), at the same cost, so nothing is left
     to drop and every binding below it is one shallower; `x = f(x)` moves the old `x`;
   - a peephole pass: copies by `2DUP`, `3DUP`, `2OVER`, `DUP`; `2DROP`; `EQUALVERIFY`, `NUMEQUALVERIFY`,
     `CHECKSIGVERIFY`; `NIP`; `1ADD`, `1SUB`; two pushes joined by `CAT` as one push.

## The scripts

The library of the live forms (86 scripts) and the object's script, compiled as their manifests pin them
(`cargo run -p kpf-artifacts -- write`). Before: `1445c40`; after: this branch.

| Family | Scripts | Before | After | Change |
|---|---|---|---|---|
| shared (10) | 10 | 17,838 | 13,440 | -24.7 % |
| object (KpfObject) | 1 | 204 | 178 | -12.7 % |
| both margins (19) | 19 | 53,886 | 38,715 | -28.2 % |
| a switch a side (28) | 28 | 109,546 | 74,665 | -31.8 % |
| token (11) | 11 | 31,795 | 18,520 | -41.8 % |
| options O1 (7) | 7 | 42,281 | 31,539 | -25.4 % |
| options O2 (4) | 4 | 84,907 | 71,159 | -16.2 % |
| options O3 (7) | 7 | 31,189 | 22,267 | -28.6 % |
| **the library and the object** | 87 | **371,646** | **270,483** | **-27.2 %** |

The scripts the typical transactions below run, and the largest of the library:

| Script | Before | After | Change |
|---|---|---|---|
| `KpfObject` | 204 | 178 | -12.7 % |
| `KpfBackedDeposit` | 630 | 521 | -17.3 % |
| `KpfOrderPlace` | 1,018 | 795 | -21.9 % |
| `KpfOrderMatchBehind` | 4,594 | 3,688 | -19.7 % |
| `KpfResTakeLeg` | 3,771 | 2,696 | -28.5 % |
| `KpfOrderMatchBehindOption` | 8,157 | 6,368 | -21.9 % |
| `KpfResTakeOption` | 3,520 | 2,425 | -31.1 % |
| `KpfBiStateBehind` | 4,559 | 3,137 | -31.2 % |
| `KpfBiStateOptionBehind` | 3,806 | 2,789 | -26.7 % |
| `KpfStmtDisputePoint` | 2,803 | 1,974 | -29.6 % |
| `KpfBiAnswerWithdrawOptionBehind` | 3,941 | 2,799 | -29.0 % |
| `KpfBiRiskOption` | 21,792 | 17,110 | -21.5 % |
| `KpfStmtApply` | 1,579 | 1,206 | -23.6 % |
| `KpfBiApplyWithdrawBehind` | 6,678 | 4,324 | -35.3 % |
| `KpfBiApplyWithdrawOptionBehind` | 5,448 | 3,445 | -36.8 % |
| `KpfResApplyLeftOptionBilateral` | 3,594 | 2,416 | -32.8 % |
| `KpfBiRiskOptionLegs` | 72,239 | 62,295 | -13.8 % |

## The typical transactions

Built offline, each verified in the script engine (`crates/kpf-cli/tests/size_v23_cli.rs`, which holds each at or
below the "after" here): bytes and compute mass as the command line says them, and the payload's bytes.

| Transaction | Bytes before | Bytes after | Change | Compute mass before | after | Payload |
|---|---|---|---|---|---|---|
| futures: reserve deposit | 1,716 | 1,581 | -7.9 % | 4,816 | 4,681 | 0 |
| futures: order place, behind | 2,278 | 2,029 | -10.9 % | 5,848 | 5,499 | 0 |
| futures: order place, in the position | 2,108 | 1,859 | -11.8 % | 5,678 | 5,329 | 0 |
| futures: order match, beside the take | 11,875 | 9,816 | -17.3 % | 15,875 | 13,616 | 0 |
| futures: position withdraw (a mark) | 6,516 | 5,068 | -22.2 % | 10,016 | 8,368 | 155 |
| futures: statement apply, with the reserve | 9,427 | 7,021 | -25.5 % | 12,857 | 10,251 | 0 |
| option: order place, writer behind | 2,547 | 2,298 | -9.8 % | 6,117 | 5,868 | 240 |
| option: order match, beside the take | 15,157 | 12,195 | -19.5 % | 18,997 | 15,835 | 0 |
| option: order match, holder behind | 9,789 | 7,948 | -18.8 % | 12,289 | 10,448 | 0 |
| option: position withdraw (the holder's mark) | 6,249 | 5,180 | -17.1 % | 10,119 | 8,950 | 182 |
| option: statement apply, with the reserve | 8,135 | 6,080 | -25.3 % | 11,565 | 9,310 | 0 |
| option: position withdraw (the writer's) | 5,937 | 4,894 | -17.6 % | 9,337 | 8,194 | 182 |
| option: statement dispute | 3,794 | 2,939 | -22.5 % | 5,994 | 5,039 | 0 |
| option: statement answer, beside the companion | 28,542 | 22,692 | -20.5 % | 32,632 | 26,582 | 0 |
| option: position close at the day | 5,938 | 4,895 | -17.6 % | 9,338 | 8,195 | 182 |
| option: statement apply (the close) | 2,692 | 2,293 | -14.8 % | 5,612 | 5,113 | 0 |
| option: reserve apply-note | 5,708 | 4,478 | -21.5 % | 8,928 | 7,598 | 0 |

The payload's bytes are counted in the bytes. A match behind a written option is 12,195 bytes, of which its two
scripts (`KpfOrderMatchBehindOption` 6,368 and `KpfResTakeOption` 2,425) are 72 %: three objects (`KpfObject`, 178
bytes each) and the arguments are most of the rest.

The compute mass is the bytes, ten grams a byte of the outputs' scripts, and 100 grams a compute budget unit of each
input (`ceil((script units - 9,999) / 10,000)`, a script unit a byte pushed and 100,000 a signature check). A byte of
script is a gram; moving a binding (`ROLL`, `TOALTSTACK`) pushes nothing, so the rewrites cost no script units.

## Tried and rejected

- **Places of one byte** (`who` of 3 bytes in place of 24): 21 bytes an operation's input, but every script's parsing
  of `who`, every object's check and every builder change, and an index of 128 or more could no longer be named. Not
  done in this branch; worth doing with the next change of `KpfObject`.
- **`who` replaced by the covenant**: an object that let any input of the library spend it where that input names an
  input of the object's id would ask every operation to hold every input of the id (most do, by `OpCovInputCount`,
  some do not). Not safe without reading all 86.
- **`l != self` and `k` of `KpfObject`**: `k` above 2 would read the age's push as a place (an object at input 8 named
  by an age of nothing), so it stays; `l != self` is implied only by a rule of the whole library (no script writes an
  object under the library's id), so it stays.
- **The entry's size checks of its arguments** (`SIZE 9 LESSTHAN VERIFY` of an `int`, some 6,000 bytes over the
  library): the compiler's own type safety; a check by `BIN2NUM` would be shorter but refuse non-minimal numbers it
  takes now. Kept.
- **The committee's scripts compiled for size**: their addresses are the committee's on testnet-10, and the day
  table's script is written for the day note's lengths. Kept as they are.

## After: the committee's silence (19 December 2026)

`docs/DESIGN-SILENCE.md`, "As built": four scripts more, compiled for size, and `KpfStmtVoid` 24 bytes longer (1,180 to
1,204): the library of 90 names, 100 outputs at its genesis (8,879 bytes, 359,969 grams at 11 KAS), still 9 KAS a copy.

| Script | Bytes | Deepest stack (of 244) |
|---|---|---|
| `KpfBiStateNoPrice` | 4,446 | 42 |
| `KpfBiStateNoPriceBehind` | 3,509 | 41 |
| `KpfBiStateNoPriceOptionBehind` | 1,430 | 30 |
| `KpfBiAnswerNoPrice` | 994 | 25 |

| Transaction (at the engine, `auditS1_no_price.rs`) | Bytes | Compute mass |
|---|---|---|
| a statement of no price, 183, one futures leg | 5,845 | 9,145 |
| the same, six legs | 6,419 | 9,819 |
| the same, 249, futures | 4,973 to 5,117 | 8,273 to 8,517 |
| the same, 249, one option leg (O3a, O3b) | 2,924 | 6,224 |
| its answer by a citation | 6,043 | 9,333 |
| its answer by a day note | 2,523 | 5,813 |
| its fallback close (`KpfStmtApply`) | 2,199 to 2,421 | 4,659 to 5,711 |
| a late one voided | 2,491 | 5,411 |

The statement of 183 bytes carries its 4,446 bytes of script: its loop over six legs is written out six times, each
with a holding fee's and an option's arithmetic. A script a family (futures and tokens; options) would take about half
of it from each statement, one name more.

## After: the hold of a statement that stands again (20 December 2026)

`docs/DESIGN-STAKE-CAP.md`, "As built": `KpfStmtHold` more (the library of 91 names, 101 outputs at its genesis, 8,966
bytes and 363,606 grams at 11 KAS, still 9 KAS a copy), the 24 answers 35 bytes shorter each (their right point pays 0.1
KAS and keeps the rest), the four applies longer by the kept bond's share, `KpfStmtDisputePoint` 10 bytes longer; and,
by decision 216 before them, `KpfBiAnswerRowOption` (1,978 to 2,023, then 1,988) and `KpfBiMergeOption` (3,990 to
4,001).

| Script | Bytes | Deepest stack (of 244) |
|---|---|---|
| `KpfStmtHold` (new) | 1,989 | 29 |
| `KpfStruck` (the record, committee family; new) | 225 | |
| `KpfStmtApply` | 1,206 to 1,279 | 23 to 25 |
| `KpfBiApplyWithdrawBehind` | 4,324 to 4,485 | 61 to 64 |
| `KpfBiApplyWithdrawLegsBehind` | 8,949 to 9,108 | |
| `KpfBiApplyWithdrawOptionBehind` | 3,445 to 3,597 | |
| `KpfStmtDisputePoint` | 1,974 to 1,984 | 22 |
| `KpfStmtAnswerRow`, `KpfBiAnswerWithdraw`, `KpfBiAnswerClose`, `KpfBiAnswerPrice` | 1,756, 2,666, 2,979, 1,418 (35 fewer each) | |

| Transaction (at the engine, `auditSC_hold.rs`, P183-O) | Bytes | Compute mass | Storage mass |
|---|---|---|---|
| a freeze | 2,962 | 5,062 | 5,064 |
| a void, the record read and written again | 4,119 | 7,769 | 55,921 |
| a thaw | 3,014 | 5,474 | 8,633 |
| an answer RIGHT of an end beside its companion, the pay its answerer's change | 22,313 | 25,843 | 8,734 |
| the same, the pay an output of another key's (not standard: decision 217) | 22,313 | 25,843 | 108,706 |
| the apply of a statement that stands again, its kept bond shared | 2,369 | 5,189 | 18,293 |

### The committee's record and the void's leg (20 December 2026)

`docs/DESIGN-STAKE-CAP.md`, "As built, the committee's side and the tool": a new committee family
(`artifacts/committee-struck/`); no script of a library or of a present committee moved but `KpfStmtHold`, whose void
takes a leg of 111 bytes (decision 230: the same 1,989 bytes, another template).

| Script | Bytes | Deepest stack (of 244) |
|---|---|---|
| `KpfCommitteeStruck` (new; `KpfCommitteeDay` 17,305) | 17,646 | 100 (its slash) |
| `KpfExitStruck` (new; `KpfExit` 4,639) | 4,964 | 70 (its slash) |
| `KpfCharge` (compiled again) | 1,819 | 28 |

| Transaction (at the engine, `auditSC_struck.rs`) | Bytes | Compute mass | Storage mass |
|---|---|---|---|
| the slash that empties a member and writes the record | 20,453 | 25,883 | 43,488 |
| a slash that takes a part | 20,366 | 25,426 | 2,614 |
| the exit's slash that writes the record | 7,684 | 10,544 | 42,397 |
| the record's copy | 726 | 2,826 | 79,923 |
| the void of a lie on P183, the record read | 4,093 | 7,743 | 51,754 |
| the void of a lie on P249-1, the record read | 4,159 | 7,809 | 55,194 |

### The record on the verdict (23 December 2026)

`docs/DESIGN-STAKE-CAP.md`, "As built, the record on the verdict": the struck committee family again
(`artifacts/committee-struck/`), in the place of the one above; no script of a library or of another committee moved.

| Script | Bytes, before | Bytes | Deepest stack (of 244) |
|---|---|---|---|
| `KpfCommitteeStruck` | 17,647 | 15,172 | 110 (its slash) |
| `KpfExitStruck` | 4,964 | 3,567 | 57 (its slash) |
| `KpfChargeStruck` (`KpfCharge` compiled for the family before) | 1,819 | 1,859 | 58 (its contest) |
| `KpfChargeSeal` (new) | | 210 | |

| Transaction (at the engine, `auditSC_struck.rs`, bonds of 5 KAS) | Bytes, before | Bytes | Compute mass | Storage mass |
|---|---|---|---|---|
| a roll (four epoch tables of 1 KAS) | 24,969 | 22,494 | 28,204 | 160,742 |
| a charge of a member, its seal with it | 19,838 | 17,491 | 23,561 | 48,742 |
| a charge of an exit (of 1 KAS, what a liar left) | | 5,885 | 10,055 | 87,923 |
| the contest | | 12,286 | 18,956 | 89,191 |
| the slash of a member: its exit and the record | 20,454 | 21,474 | 27,674 | 83,153 |
| the slash of an exit: the record | 7,684 | 6,402 | 9,932 | 82,058 |
| a forfeit, its exit with it | | 19,289 | 26,459 | 41,376 |
| an upheld charge cleared; a lapsed one of an exit | | 17,876; 6,263 | 22,266; 9,063 | 2,030; 41,193 |
| a member leaves; an exit withdrawn | | 19,112; 3,947 | 24,912; 5,667 | 4,075; 756 |

After review SC2 (24 December 2026) `KpfExitStruck` is 3,548 bytes and `KpfChargeStruck` 1,870, and these transactions
are 8 bytes shorter to 11 longer: `docs/DESIGN-STAKE-CAP.md`, "As built, after review SC2".

## After: one script a call, and the compiler again (23 December 2026)

`docs/DESIGN-SPLIT.md` (decisions 266 to 275) took up the two largest cuts left: a script with several entries or cases
is compiled into one of each (61 scripts in the place of 20, the library of 132 names), and the companion of an option's
liquidation checks what its search finds instead of trying every cut. Before the split the compiler was taken further
(`vendor/silverscript/UPSTREAM.md`, change 6), with no source changed: the library's 290,839 bytes to about 260,500, and
254,866 with three phrases of the sources written shorter. Before: `ed365965`; after: this branch. Nothing was run on a
node: **the library is a new one**, and the committee's scripts are the same.

| Transaction | Bytes before | after | Change | Compute mass before | after | Payload |
|---|---|---|---|---|---|---|
| both margins: order place | 1,863 | 1,671 | -10.3 % | 5,333 | 5,141 | 0 |
| both margins: order match | 4,005 | 3,836 | -4.2 % | 6,305 | 6,136 | 0 |
| both margins: order cancel | 2,160 | 1,473 | -31.8 % | 5,250 | 4,563 | 0 |
| both margins: position withdraw | 4,438 | 2,919 | -34.2 % | 7,738 | 6,219 | 155 |
| both margins: statement apply (the withdrawal) | 2,366 | 1,799 | -24.0 % | 5,186 | 4,619 | 0 |
| both margins: position close | 4,438 | 2,684 | -39.5 % | 7,738 | 5,884 | 155 |
| both margins: statement apply (the close) | 2,331 | 1,764 | -24.3 % | 5,141 | 4,574 | 0 |
| both margins: a ticket placed | 7,565 | 1,460 | -80.7 % | 11,135 | 4,930 | 0 |
| both margins: a ticket executed (the close) | 5,015 | 3,700 | -26.2 % | 8,785 | 7,370 | 155 |
| both margins: a ticket cancelled | 7,443 | 1,285 | -82.7 % | 10,633 | 4,375 | 0 |
| both margins: statement dispute | 2,950 | 1,421 | -51.8 % | 5,050 | 3,521 | 0 |
| both margins: statement answer (the end) | 4,592 | 4,270 | -7.0 % | 7,252 | 6,930 | 0 |
| futures: order match, beside the take | 9,816 | 8,582 | -12.6 % | 13,616 | 12,382 | 0 |
| futures: order place, behind | 2,029 | 1,837 | -9.5 % | 5,499 | 5,307 | 0 |
| futures: order place, in the position | 1,859 | 1,667 | -10.3 % | 5,329 | 5,137 | 0 |
| futures: position withdraw (a mark) | 5,068 | 3,753 | -25.9 % | 8,368 | 7,053 | 155 |
| futures: reserve deposit | 1,581 | 1,493 | -5.6 % | 4,681 | 4,593 | 0 |
| futures: statement apply, with the reserve | 7,182 | 5,973 | -16.8 % | 10,412 | 9,203 | 0 |
| option: order match, beside the take | 12,195 | 8,265 | -32.2 % | 15,835 | 11,805 | 0 |
| option: order match, holder behind | 7,948 | 4,155 | -47.7 % | 10,448 | 6,555 | 0 |
| option: order place, writer behind | 2,298 | 2,106 | -8.4 % | 5,868 | 5,576 | 240 |
| option: position close at the day | 4,895 | 3,597 | -26.5 % | 8,195 | 6,897 | 182 |
| option: position withdraw (the holder's mark) | 5,180 | 3,664 | -29.3 % | 8,950 | 7,334 | 182 |
| option: position withdraw (the writer's) | 4,894 | 4,187 | -14.4 % | 8,194 | 7,487 | 182 |
| option: reserve apply-note | 4,478 | 4,225 | -5.6 % | 7,598 | 7,345 | 0 |
| option: statement answer, beside the companion | 22,605 | 7,570 | -66.5 % | 26,135 | 10,800 | 0 |
| option: answer of an end of five legs (at the engine, `auditO2_merge.rs`) | 68,900 | 17,043 | -75.3 % | 74,430 | 21,173 | 0 |
| option: answer of a whole liquidation of five legs (the same) | 68,393 | 26,035 | -61.9 % | 75,183 | 31,025 | 0 |
| option: statement apply (the close) | 2,366 | 1,799 | -24.0 % | 5,186 | 4,619 | 0 |
| option: statement apply, with the reserve | 6,232 | 5,070 | -18.6 % | 9,462 | 8,300 | 0 |
| option: statement dispute | 2,949 | 1,420 | -51.8 % | 5,049 | 3,520 | 0 |

A trade of one futures leg with both margins in the position, entry to exit (an order placed, its half of the match, the
close stated and applied) is 8,037 bytes, from 10,634.

**After review SP** (24 December 2026; `docs/DESIGN-SPLIT.md`, "The corrections of review SP"), those that moved, bytes and
compute mass: a futures match beside the take 8,601 and 12,401; an option's 8,284 and 11,824; an option's end answered
beside the companion 7,599 and 10,829; of an end of five legs 17,234 and 21,364; of a whole liquidation of five legs
26,096 and 31,086. New: a leg taken out of an option position of three legs through a ticket, 5,100 bytes. An
answer of a price is 43 bytes longer (`KpfPriceCite` 2,074 bytes, 2,033 before).

**After the review of the compiler** (24 December 2026; `docs/REVIEW-COMPILER-6.md`, finding 3): a sum with nothing and a
product with one are left out only of a number the VM computed. The library's 132 scripts are 336,887 bytes, from 336,816:
nine scripts longer by 2 to 19 bytes, listed there. Those of the transactions above that moved, bytes and compute mass: a
position's withdrawal with both margins in it 2,926 and 6,226; its apply, and an option's apply of a close, 1,805 and
4,625; the apply of a close of futures 1,770 and 4,580. A trade of one futures leg, entry to exit, is 8,043 bytes.

**After review A24A** (24 December 2026; `docs/DESIGN-STAKE-CAP.md`, "As built, after review A24A"): the library's 132
scripts are 336,762 bytes, from 336,887. An answer's age is one product in place of a test, and its mark a sum in place of
a branch. The transactions that moved, bytes and compute mass: an answer of the end with both margins 4,261 and 6,921, of an
option's beside the companion 7,590 and 10,820, a dispute 1,420 and 3,520 (an option's 1,419 and 3,519), a price 6,302 bytes from 6,305;
a thaw 2,929 and 5,499.

| Script | Before | After | |
|---|---|---|---|
| `KpfBiAnswerClose` | 2,680 | 2,671 | -9 |
| `KpfBiAnswerCloseBehind` | 2,270 | 2,260 | -10 |
| `KpfBiAnswerCloseLegsBehind` | 3,004 | 2,994 | -10 |
| `KpfBiAnswerCloseOption` | 1,921 | 1,911 | -10 |
| `KpfBiAnswerCloseOptionBehind` | 1,831 | 1,822 | -9 |
| `KpfBiAnswerCloseOptionLegs` | 1,907 | 1,898 | -9 |
| `KpfBiAnswerCloseToken` | 2,418 | 2,408 | -10 |
| `KpfBiAnswerCloseTokenBehind` | 2,167 | 2,158 | -9 |
| `KpfBiAnswerPrice` | 1,312 | 1,309 | -3 |
| `KpfBiAnswerPriceBehind` | 1,312 | 1,309 | -3 |
| `KpfBiAnswerPriceHoldingFee` | 1,313 | 1,310 | -3 |
| `KpfBiAnswerPriceHoldingFeeBehind` | 1,338 | 1,335 | -3 |
| `KpfBiAnswerPriceLegsBehind` | 1,320 | 1,317 | -3 |
| `KpfBiAnswerPriceOption` | 1,761 | 1,759 | -2 |
| `KpfBiAnswerPriceToken` | 1,484 | 1,492 | +8 |
| `KpfBiAnswerRowHoldingFee` | 1,643 | 1,633 | -10 |
| `KpfBiAnswerRowOption` | 1,883 | 1,874 | -9 |
| `KpfBiAnswerWithdraw` | 2,456 | 2,446 | -10 |
| `KpfBiAnswerWithdrawBehind` | 2,582 | 2,572 | -10 |
| `KpfBiAnswerWithdrawOption` | 2,593 | 2,583 | -10 |
| `KpfBiAnswerWithdrawOptionBehind` | 2,484 | 2,475 | -9 |
| `KpfBiAnswerWithdrawOptionLegs` | 2,593 | 2,583 | -10 |
| `KpfBiAnswerWithdrawToken` | 1,813 | 1,804 | -9 |
| `KpfStmtAnswerRow` | 1,654 | 1,644 | -10 |
| `KpfStmtDisputeDismiss` | 723 | 697 | -26 |
| `KpfStmtDisputeLapse` | 702 | 663 | -39 |
| `KpfStmtDisputeOpen` | 478 | 477 | -1 |
| `KpfStmtHold` | 1,812 | 1,925 | +113 |

**After A24A-3** (the same day; decisions 360 to 363 there): 336,826 bytes, 64 more. The close with no cut is asked in the
ticket's closes too, which asked nothing; the plain closes lose the test of the kind. A ticket's close executed is 3,717 bytes and 7,387 of compute mass, from 3,700
and 7,370.

| Script | Before | After | |
|---|---|---|---|
| `KpfBiStateTokenWithdraw` | 1,623 | 1,638 | +15 |
| `KpfStmtAnswerRow` | 1,644 | 1,646 | +2 |
| `KpfBiAnswerRowHoldingFee` | 1,633 | 1,642 | +9 |
| `KpfBiAnswerRowOption` | 1,874 | 1,876 | +2 |
| `KpfBiStateClose`, `...CloseBehind`, `...CloseLegsBehind`, `...CloseOption`, `...CloseHeldOption`, `...CloseWrittenOption` | 1,012; 1,517; 1,521; 1,030; 1,500; 1,514 | 1,006; 1,511; 1,515; 1,024; 1,494; 1,508 | -6 each |
| `KpfBiStateTicketClose` | 1,474 | 1,491 | +17 |
| `KpfBiStateTicketCloseBehind` | 1,950 | 1,969 | +19 |
| `KpfBiStateTicketLegsBehind` | 2,825 | 2,848 | +23 |
| `KpfBiStateTicketOption` | 2,434 | 2,447 | +13 |

**After the fixes of audits A24B and A24C** (24 December 2026; `docs/audit/REVIEW-A24C-reserves.md`, "Bytes"): a script
that pays at an output counted from the last asks what its transaction's other inputs are, 73 to 77 bytes in each. The
library's 132 scripts are 340,910 bytes, from 336,826. Bytes and compute mass: the answer of an end 4,337 and 6,997; an
apply of a close of futures 1,846 and 4,656, of a withdrawal and of an option's close 1,881 and 4,701; an apply with the
reserve 6,012 and 9,242, an option's 5,147 and 8,377; an option's note applied 4,300 and 7,420; an option's answer beside
the companion 7,666 and 10,896. A trade of one futures leg, entry to exit, is 8,119 bytes.

**After decisions 364 to 367** (the same day), on the library above: 340,618 bytes, from 340,910: 292 fewer. The dispute
writes the mark, so no answer builds a second hash of its statement. Bytes and compute mass: a dispute 1,598 and 3,698, from
1,420 and 3,520; an answer of the end with both margins 4,319 and 6,979, from 4,337 and 6,997; of an option's beside the
companion 7,648 and 10,878, from 7,666 and 10,896.

| Script | Change |
|---|---|
| the other 13 answers of an end | -22 each; `KpfBiAnswerWithdrawToken` -27 |
| `KpfStmtAnswerRow`, `KpfBiAnswerRowHoldingFee`, `KpfBiAnswerRowOption` | -23, -21, -22 |
| the 5 price answers of futures; of an option; of a token position | -28 each; -29; -38 |
| `KpfStmtDisputeOpen` | 477 to 655 |
| `KpfStmtDisputeLapse` | 738 to 791 |
| `KpfStmtDisputeDismiss` | 773 to 822 |
| `KpfStmtHold` | 2,078 to 2,077 |
| `KpfBiAnswerNoPrice` | 1,043 to 1,058 (367) |

## What is next, by size

- Arguments another input of the same transaction already shows: the take of a match reads the terms and an order's
  numbers that the match's own arguments hold (some 280 bytes), an option's answer what its companion was shown (some
  560). `docs/DESIGN-SPLIT.md`, 4.
- A match beside a take is 8,582 bytes still, 5,219 of them its two scripts and 465 its three objects'; what it carries
  besides is the terms, two orders and a reserve shown, and its outputs. Two sides behind take twice the take.
- The companion of several legs is 10,741 to 20,080 bytes of script where a proof is shown (62,295 before), and 48,857
  where none can be: its size is five legs' work written out.
- The 240 bytes of an option order's payload (above), with the readers' rewrite.
- `PICK`s were 29 % of the library's bytes at the first compile for size: dropping a binding whose last read is in a branch, or in a statement
  the moves do not reach, would take more of them below a depth of 16.

## How it was measured

- The engine: `crypto/txscript/src` of the cargo checkouts of rusty-kaspa `01b532e` (v2.1.0) and `2607c46` (v2.3.0)
  compared file by file; `consensus/core/src/mass` and `hashing` too.
- The scripts: the manifests of `contracts/artifacts/` before and after; a script's size from its source:
  `cargo run -p kpf-artifacts -- size contracts/X.sil`.
- The transactions: `cargo test -p kpf-cli --test size_v23_cli -- --nocapture` (the lines `SIZE ...`), the same test
  run on a copy of `1445c40` for "before".
